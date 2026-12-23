//! PDF → Word (.docx).
//!
//! * **Editable** reconstructs paragraphs with their fonts, sizes, weights, colours, alignment and indentation,
//!   rebuilds ruled grids as native Word tables (including horizontally merged cells), and places pictures
//!   in reading order.
//! * **Layout** keeps the page look: a background picture of each page's graphics (text removed) behind
//!   editable, absolutely positioned text frames.
//! * **Visual** inserts each page as a picture (pixel-faithful, not editable).
//! * **Auto** uses Editable and falls back to OCR (when Tesseract is installed) or a page picture for pages
//!   that have no selectable text.

use std::io::{Cursor, Read, Write};

use anyhow::{Result, anyhow};
use docx_rs::*;
use image::DynamicImage;
use pdfium_render::prelude::*;

use super::geometry::PageFrame;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum WordMode {
    #[default]
    Auto,
    Editable,
    Layout,
    Visual,
}

impl WordMode {
    pub const ALL: [WordMode; 4] = [WordMode::Auto, WordMode::Editable, WordMode::Layout, WordMode::Visual];
    pub fn label(self) -> &'static str {
        match self {
            WordMode::Auto => "Automatic (recommended)",
            WordMode::Editable => "Editable text & tables",
            WordMode::Layout => "Exact layout",
            WordMode::Visual => "Page pictures",
        }
    }
    pub fn hint(self) -> &'static str {
        match self {
            WordMode::Auto => "Editable paragraphs and tables; scanned pages use OCR or a picture.",
            WordMode::Editable => "Flowing paragraphs, native Word tables and pictures. Best for editing.",
            WordMode::Layout => "Page artwork behind positioned text boxes. Looks like the PDF, text stays editable.",
            WordMode::Visual => "Every page as an image. Pixel-faithful but not editable.",
        }
    }
}

#[derive(Clone, Debug)]
pub struct WordOptions {
    pub mode: WordMode,
    pub ocr: bool,
    pub ocr_language: String,
}

impl Default for WordOptions {
    fn default() -> Self {
        Self { mode: WordMode::Auto, ocr: true, ocr_language: "eng".into() }
    }
}

#[derive(Clone, Debug, Default)]
pub struct WordReport {
    pub pages: usize,
    pub pages_without_text: usize,
    pub ocr_pages: usize,
    pub picture_pages: usize,
    pub tables: usize,
    pub images: usize,
    pub paragraphs: usize,
    pub warnings: Vec<String>,
}

// ---------------------------------------------------------------------------------------------------------
// Extraction

#[derive(Clone, Debug)]
struct Glyph {
    ch: char,
    x0: f32,
    x1: f32,
    top: f32,
    bottom: f32,
    size: f32,
    style: Style,
}

#[derive(Clone, Debug, PartialEq)]
struct Style {
    font: String,
    size: f32,
    bold: bool,
    italic: bool,
    color: [u8; 3],
}

#[derive(Clone, Debug)]
struct RunText {
    text: String,
    style: Style,
}

#[derive(Clone, Debug)]
struct Line {
    x0: f32,
    x1: f32,
    top: f32,
    bottom: f32,
    size: f32,
    runs: Vec<RunText>,
}

impl Line {
    fn text(&self) -> String {
        self.runs.iter().map(|r| r.text.as_str()).collect()
    }
    fn center_y(&self) -> f32 {
        (self.top + self.bottom) / 2.0
    }
}

#[derive(Clone, Debug)]
struct PageImage {
    x0: f32,
    top: f32,
    width: f32,
    height: f32,
    png: Vec<u8>,
    px: (u32, u32),
}

#[derive(Clone, Debug)]
struct TableGrid {
    xs: Vec<f32>,
    ys: Vec<f32>,
    verticals: Vec<(f32, f32, f32)>,
}

impl TableGrid {
    fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.xs[0] - 1.0 && x <= *self.xs.last().unwrap() + 1.0 && y >= self.ys[0] - 1.0 && y <= *self.ys.last().unwrap() + 1.0
    }
    fn top(&self) -> f32 {
        self.ys[0]
    }
    fn has_vertical(&self, x: f32, y_mid: f32) -> bool {
        self.verticals.iter().any(|(vx, y0, y1)| (vx - x).abs() < 2.5 && *y0 <= y_mid + 0.5 && *y1 >= y_mid - 0.5)
    }
}

struct PageContent {
    width: f32,
    height: f32,
    lines: Vec<Line>,
    images: Vec<PageImage>,
    tables: Vec<TableGrid>,
    char_count: usize,
}

fn clean_font_name(raw: &str) -> String {
    let name = raw.split('+').next_back().unwrap_or(raw);
    let base = name.split([',', '-']).next().unwrap_or(name);
    let base = base.trim_end_matches("MT").trim_end_matches("PS").trim_end_matches("PSMT");
    let known = [
        ("TimesNewRoman", "Times New Roman"),
        ("Times", "Times New Roman"),
        ("Arial", "Arial"),
        ("Helvetica", "Arial"),
        ("Calibri", "Calibri"),
        ("Cambria", "Cambria"),
        ("Courier", "Courier New"),
        ("Verdana", "Verdana"),
        ("Tahoma", "Tahoma"),
        ("Georgia", "Georgia"),
        ("Garamond", "Garamond"),
        ("SegoeUI", "Segoe UI"),
        ("Segoe", "Segoe UI"),
        ("Century", "Century Gothic"),
        ("BookAntiqua", "Book Antiqua"),
        ("Symbol", "Symbol"),
        ("Wingdings", "Wingdings"),
    ];
    for (key, family) in known {
        if base.replace(' ', "").to_lowercase().starts_with(&key.to_lowercase()) {
            return family.to_string();
        }
    }
    // Insert spaces into CamelCase names ("BookmanOldStyle" -> "Bookman Old Style").
    let mut out = String::new();
    for (i, ch) in base.chars().enumerate() {
        if i > 0 && ch.is_uppercase() && !out.ends_with(' ') {
            out.push(' ');
        }
        out.push(ch);
    }
    if out.is_empty() { "Calibri".into() } else { out }
}

fn extract_page(doc: &PdfDocument, page: &PdfPage) -> PageContent {
    let frame = PageFrame::of(page);
    let (width, height) = frame.display_size();
    let mut glyphs: Vec<Option<Glyph>> = Vec::new();
    if let Ok(text) = page.text() {
        for ch in text.chars().iter() {
            let Some(c) = ch.unicode_char() else { continue };
            let generated = ch.is_generated().unwrap_or(false);
            if c == '\r' || c == '\n' {
                glyphs.push(None);
                continue;
            }
            if c == '\u{2}' || c == '\u{0}' || (c.is_control() && c != '\t') {
                continue;
            }
            let Ok(bounds) = ch.loose_bounds() else { continue };
            let rect = frame.rect_to_display(&bounds);
            let size = ch.scaled_font_size().value.max(1.0);
            if generated && c != ' ' {
                continue;
            }
            let name = ch.font_name();
            let lower = name.to_lowercase();
            let bold = ch.font_weight().map(|w| matches!(w, PdfFontWeight::Weight600 | PdfFontWeight::Weight700Bold | PdfFontWeight::Weight800 | PdfFontWeight::Weight900)).unwrap_or(false)
                || lower.contains("bold")
                || lower.contains("black")
                || lower.contains("heavy")
                || ch.render_mode().map(|m| m == PdfPageTextRenderMode::FilledThenStroked).unwrap_or(false);
            let italic = ch.font_is_italic() || lower.contains("italic") || lower.contains("oblique");
            let color = ch.fill_color().map(|c| [c.red(), c.green(), c.blue()]).unwrap_or([0, 0, 0]);
            glyphs.push(Some(Glyph {
                ch: c,
                x0: rect[0],
                x1: rect[0] + rect[2],
                top: rect[1],
                bottom: rect[1] + rect[3],
                size,
                style: Style { font: clean_font_name(&name), size: (size * 2.0).round() / 2.0, bold, italic, color },
            }));
        }
    }
    let char_count = glyphs.iter().flatten().filter(|g| !g.ch.is_whitespace()).count();
    let lines = build_lines(&glyphs);

    let mut images = Vec::new();
    let mut segments = Vec::new();
    for object in page.objects().iter() {
        collect_objects(doc, &object, &frame, &mut images, &mut segments);
    }
    let tables = detect_tables(&segments, width, height);
    PageContent { width, height, lines, images, tables, char_count }
}

fn collect_objects(doc: &PdfDocument, object: &PdfPageObject, frame: &PageFrame, images: &mut Vec<PageImage>, segments: &mut Vec<[f32; 4]>) {
    match object {
        PdfPageObject::Image(image) => {
            let Ok(bounds) = object.bounds() else { return };
            let rect = frame.rect_to_display(&bounds.to_rect());
            if rect[2] < 10.0 || rect[3] < 10.0 {
                return;
            }
            if let Ok(img) = image.get_processed_image(doc).or_else(|_| image.get_raw_image()) {
                let img = limit_size(img, 2200);
                let px = (img.width(), img.height());
                let mut png = Vec::new();
                if img.write_to(&mut Cursor::new(&mut png), image::ImageFormat::Png).is_ok() {
                    images.push(PageImage { x0: rect[0], top: rect[1], width: rect[2], height: rect[3], png, px });
                }
            }
        }
        PdfPageObject::Path(path) => {
            let Ok(bounds) = object.bounds() else { return };
            let r = frame.rect_to_display(&bounds.to_rect());
            let stroked = path.is_stroked().unwrap_or(false);
            let filled = path.fill_mode().map(|m| m != PdfPathFillMode::None).unwrap_or(false);
            if !stroked && !filled {
                return;
            }
            if r[3] <= 3.0 && r[2] > 6.0 {
                segments.push([r[0], r[1] + r[3] / 2.0, r[0] + r[2], r[1] + r[3] / 2.0]);
            } else if r[2] <= 3.0 && r[3] > 6.0 {
                segments.push([r[0] + r[2] / 2.0, r[1], r[0] + r[2] / 2.0, r[1] + r[3]]);
            } else if stroked && r[2] > 12.0 && r[3] > 8.0 {
                // Rectangle outlines (cell borders drawn as boxes): use their four edges.
                let (x0, y0, x1, y1) = (r[0], r[1], r[0] + r[2], r[1] + r[3]);
                segments.push([x0, y0, x1, y0]);
                segments.push([x0, y1, x1, y1]);
                segments.push([x0, y0, x0, y1]);
                segments.push([x1, y0, x1, y1]);
            }
        }
        PdfPageObject::XObjectForm(form) => {
            for child in form.iter() {
                collect_objects(doc, &child, frame, images, segments);
            }
        }
        _ => {}
    }
}

fn limit_size(img: DynamicImage, max_side: u32) -> DynamicImage {
    if img.width().max(img.height()) > max_side { img.thumbnail(max_side, max_side) } else { img }
}

fn build_lines(glyphs: &[Option<Glyph>]) -> Vec<Line> {
    let mut lines: Vec<Line> = Vec::new();
    let mut current: Vec<Glyph> = Vec::new();
    let flush = |current: &mut Vec<Glyph>, lines: &mut Vec<Line>| {
        if current.iter().any(|g| !g.ch.is_whitespace()) {
            lines.extend(split_fragments(std::mem::take(current)));
        }
        current.clear();
    };
    for entry in glyphs {
        let Some(g) = entry else {
            flush(&mut current, &mut lines);
            continue;
        };
        if let Some(last) = current.iter().rev().find(|x| !x.ch.is_whitespace()) {
            let base_last = last.bottom;
            let size = last.size.max(g.size);
            let new_line = (g.bottom - base_last).abs() > size * 0.55 && !g.ch.is_whitespace();
            let backwards = g.x0 < last.x0 - size * 0.8 && !g.ch.is_whitespace();
            if new_line || backwards {
                flush(&mut current, &mut lines);
            }
        }
        current.push(g.clone());
    }
    flush(&mut current, &mut lines);
    lines.sort_by(|a, b| {
        let same_row = (a.center_y() - b.center_y()).abs() < a.size.min(b.size) * 0.45;
        if same_row { a.x0.total_cmp(&b.x0) } else { a.top.total_cmp(&b.top) }
    });
    lines
}

/// Splits one visual line into fragments where there is a wide horizontal gap (columns, table cells).
fn split_fragments(glyphs: Vec<Glyph>) -> Vec<Line> {
    let mut parts: Vec<Vec<Glyph>> = vec![Vec::new()];
    let mut last_x1: Option<f32> = None;
    for g in glyphs {
        if !g.ch.is_whitespace() {
            if let Some(x1) = last_x1 {
                if g.x0 - x1 > g.size * 2.2 {
                    parts.push(Vec::new());
                }
            }
            last_x1 = Some(g.x1);
        }
        parts.last_mut().unwrap().push(g);
    }
    parts.into_iter().filter_map(make_line).collect()
}

fn make_line(glyphs: Vec<Glyph>) -> Option<Line> {
    let visible: Vec<&Glyph> = glyphs.iter().filter(|g| !g.ch.is_whitespace()).collect();
    if visible.is_empty() {
        return None;
    }
    let x0 = visible.iter().map(|g| g.x0).fold(f32::MAX, f32::min);
    let x1 = visible.iter().map(|g| g.x1).fold(f32::MIN, f32::max);
    let top = visible.iter().map(|g| g.top).fold(f32::MAX, f32::min);
    let bottom = visible.iter().map(|g| g.bottom).fold(f32::MIN, f32::max);
    let mut sizes: Vec<f32> = visible.iter().map(|g| g.size).collect();
    sizes.sort_by(f32::total_cmp);
    let size = sizes[sizes.len() / 2];

    let mut runs: Vec<RunText> = Vec::new();
    let mut previous: Option<&Glyph> = None;
    for g in glyphs.iter() {
        // Insert a space where the PDF positioned words apart without a space character.
        if let Some(p) = previous {
            if !p.ch.is_whitespace() && !g.ch.is_whitespace() && g.x0 - p.x1 > g.size * 0.22 {
                if let Some(run) = runs.last_mut() {
                    run.text.push(' ');
                }
            }
        }
        let style = if g.ch.is_whitespace() { runs.last().map(|r| r.style.clone()).unwrap_or_else(|| g.style.clone()) } else { g.style.clone() };
        match runs.last_mut() {
            Some(run) if run.style == style => run.text.push(g.ch),
            _ => runs.push(RunText { text: g.ch.to_string(), style }),
        }
        previous = Some(g);
    }
    if let Some(last) = runs.last_mut() {
        let trimmed = last.text.trim_end().to_string();
        last.text = trimmed;
    }
    if let Some(first) = runs.first_mut() {
        let trimmed = first.text.trim_start().to_string();
        first.text = trimmed;
    }
    runs.retain(|r| !r.text.is_empty());
    Some(Line { x0, x1, top, bottom, size, runs })
}

fn cluster(values: &mut Vec<f32>, tolerance: f32) -> Vec<f32> {
    values.sort_by(f32::total_cmp);
    let mut out: Vec<f32> = Vec::new();
    let mut group: Vec<f32> = Vec::new();
    for v in values.iter() {
        if let Some(last) = group.last() {
            if v - last > tolerance {
                out.push(group.iter().sum::<f32>() / group.len() as f32);
                group.clear();
            }
        }
        group.push(*v);
    }
    if !group.is_empty() {
        out.push(group.iter().sum::<f32>() / group.len() as f32);
    }
    out
}

fn detect_tables(segments: &[[f32; 4]], page_w: f32, page_h: f32) -> Vec<TableGrid> {
    let horizontals: Vec<(f32, f32, f32)> = segments.iter().filter(|s| (s[1] - s[3]).abs() < 0.5).map(|s| (s[1], s[0].min(s[2]), s[0].max(s[2]))).collect();
    let verticals: Vec<(f32, f32, f32)> = segments.iter().filter(|s| (s[0] - s[2]).abs() < 0.5).map(|s| (s[0], s[1].min(s[3]), s[1].max(s[3]))).collect();
    if horizontals.len() < 2 || verticals.len() < 2 {
        return Vec::new();
    }
    // Union horizontals connected through a crossing vertical.
    let n = horizontals.len();
    let mut parent: Vec<usize> = (0..n).collect();
    fn find(p: &mut Vec<usize>, i: usize) -> usize {
        let mut i = i;
        while p[i] != i {
            p[i] = p[p[i]];
            i = p[i];
        }
        i
    }
    for v in &verticals {
        let crossing: Vec<usize> = horizontals.iter().enumerate().filter(|(_, h)| v.0 >= h.1 - 2.0 && v.0 <= h.2 + 2.0 && h.0 >= v.1 - 2.0 && h.0 <= v.2 + 2.0).map(|(i, _)| i).collect();
        for pair in crossing.windows(2) {
            let (a, b) = (find(&mut parent, pair[0]), find(&mut parent, pair[1]));
            if a != b {
                parent[a] = b;
            }
        }
    }
    let mut groups: std::collections::HashMap<usize, Vec<usize>> = std::collections::HashMap::new();
    for i in 0..n {
        let root = find(&mut parent, i);
        groups.entry(root).or_default().push(i);
    }
    let mut tables = Vec::new();
    for members in groups.values() {
        if members.len() < 2 {
            continue;
        }
        let x_min = members.iter().map(|i| horizontals[*i].1).fold(f32::MAX, f32::min);
        let x_max = members.iter().map(|i| horizontals[*i].2).fold(f32::MIN, f32::max);
        let mut ys: Vec<f32> = members.iter().map(|i| horizontals[*i].0).collect();
        let ys = cluster(&mut ys, 2.5);
        let (y_min, y_max) = (ys[0], *ys.last().unwrap());
        let inside: Vec<(f32, f32, f32)> = verticals.iter().copied().filter(|v| v.0 >= x_min - 2.0 && v.0 <= x_max + 2.0 && v.2 >= y_min - 2.0 && v.1 <= y_max + 2.0).collect();
        let mut xs: Vec<f32> = inside.iter().map(|v| v.0).collect();
        xs.push(x_min);
        xs.push(x_max);
        let xs = cluster(&mut xs, 2.5);
        if ys.len() < 2 || xs.len() < 2 || (ys.len() - 1) * (xs.len() - 1) < 2 {
            continue;
        }
        // Ignore page borders / frames that cover nearly the whole page.
        if (x_max - x_min) > page_w * 0.97 && (y_max - y_min) > page_h * 0.9 {
            continue;
        }
        if (y_max - y_min) < 8.0 {
            continue;
        }
        tables.push(TableGrid { xs, ys, verticals: inside });
    }
    tables.sort_by(|a, b| a.top().total_cmp(&b.top()));
    tables
}

// ---------------------------------------------------------------------------------------------------------
// Word building

const TWIP: f32 = 20.0;
const EMU_PER_PT: f32 = 12700.0;

fn run_for(text: &str, style: &Style) -> Run {
    let mut run =
        Run::new().add_text(text).size(((style.size * 2.0).round() as usize).clamp(2, 3276)).fonts(RunFonts::new().ascii(&style.font).hi_ansi(&style.font).cs(&style.font).east_asia(&style.font));
    if style.bold {
        run = run.bold();
    }
    if style.italic {
        run = run.italic();
    }
    if style.color != [0, 0, 0] {
        run = run.color(format!("{:02X}{:02X}{:02X}", style.color[0], style.color[1], style.color[2]));
    }
    run
}

fn paragraph_from_runs(runs: &[RunText]) -> Paragraph {
    let mut p = Paragraph::new();
    for run in runs {
        p = p.add_run(run_for(&run.text, &run.style));
    }
    p
}

fn pic_inline(png: Vec<u8>, px: (u32, u32), width_pt: f32, height_pt: f32) -> Pic {
    Pic::new_with_dimensions(png, px.0, px.1).size((width_pt * EMU_PER_PT) as u32, (height_pt * EMU_PER_PT) as u32)
}

enum Block {
    Paragraph(Paragraph),
    /// A paragraph whose "space before" is filled in from the vertical gap to the previous block.
    Spaced(Paragraph, LineSpacing),
    Table(Table),
}

struct Margins {
    left: f32,
    right: f32,
    top: f32,
    bottom: f32,
}

fn page_margins(content: &PageContent) -> Margins {
    let xs = content.lines.iter().map(|l| l.x0).chain(content.images.iter().map(|i| i.x0)).chain(content.tables.iter().map(|t| t.xs[0]));
    let left = xs.fold(f32::MAX, f32::min);
    let right_edge = content.lines.iter().map(|l| l.x1).chain(content.images.iter().map(|i| i.x0 + i.width)).chain(content.tables.iter().map(|t| *t.xs.last().unwrap())).fold(f32::MIN, f32::max);
    let top = content.lines.iter().map(|l| l.top).chain(content.images.iter().map(|i| i.top)).fold(f32::MAX, f32::min);
    let bottom_edge = content.lines.iter().map(|l| l.bottom).chain(content.images.iter().map(|i| i.top + i.height)).fold(f32::MIN, f32::max);
    let clamp = |v: f32, default: f32| if v.is_finite() { v.clamp(18.0, 90.0) } else { default };
    Margins { left: clamp(left, 72.0), right: clamp(content.width - right_edge, 72.0), top: clamp(top - 4.0, 54.0), bottom: clamp(content.height - bottom_edge - 4.0, 54.0) }
}

fn editable_blocks(content: &PageContent, margins: &Margins, report: &mut WordReport) -> Vec<(f32, f32, Block)> {
    let mut blocks: Vec<(f32, f32, Block)> = Vec::new();
    let text_left = margins.left;
    let text_right = content.width - margins.right;
    let text_width = (text_right - text_left).max(72.0);

    // Tables.
    let mut in_table = vec![false; content.lines.len()];
    for grid in &content.tables {
        let rows = grid.ys.len() - 1;
        let cols = grid.xs.len() - 1;
        let mut cells: Vec<Vec<Vec<&Line>>> = vec![vec![Vec::new(); cols]; rows];
        for (i, line) in content.lines.iter().enumerate() {
            let cx = (line.x0 + line.x1) / 2.0;
            let cy = line.center_y();
            if !grid.contains(cx, cy) {
                continue;
            }
            let Some(r) = grid.ys.windows(2).position(|w| cy >= w[0] - 1.0 && cy <= w[1] + 1.0) else { continue };
            let c = grid.xs.windows(2).position(|w| line.x0 + 1.0 >= w[0] - 2.0 && line.x0 + 1.0 <= w[1]).unwrap_or_else(|| grid.xs.windows(2).position(|w| cx >= w[0] && cx <= w[1]).unwrap_or(0));
            cells[r][c].push(line);
            in_table[i] = true;
        }
        let widths: Vec<usize> = grid.xs.windows(2).map(|w| ((w[1] - w[0]) * TWIP).max(200.0) as usize).collect();
        let mut table_rows = Vec::new();
        for (r, row) in cells.iter().enumerate() {
            let y_mid = (grid.ys[r] + grid.ys[r + 1]) / 2.0;
            let mut row_cells = Vec::new();
            let mut c = 0;
            while c < cols {
                // Merge cells across missing internal vertical rules.
                let mut span = 1;
                while c + span < cols && !grid.has_vertical(grid.xs[c + span], y_mid) {
                    span += 1;
                }
                let mut lines: Vec<&Line> = (c..c + span).flat_map(|k| row[k].iter().copied()).collect();
                lines.sort_by(|a, b| a.top.total_cmp(&b.top).then(a.x0.total_cmp(&b.x0)));
                let width: usize = widths[c..c + span].iter().sum();
                let mut cell = TableCell::new().width(width, WidthType::Dxa).vertical_align(VAlignType::Center);
                if span > 1 {
                    cell = cell.grid_span(span);
                }
                if lines.is_empty() {
                    cell = cell.add_paragraph(Paragraph::new());
                } else {
                    let cell_left = grid.xs[c];
                    let cell_right = grid.xs[c + span];
                    for paragraph in group_paragraphs(&lines, cell_left, cell_right) {
                        cell = cell.add_paragraph(paragraph.0.line_spacing(LineSpacing::new().before(0).after(0)));
                    }
                }
                row_cells.push(cell);
                c += span;
            }
            let height = (grid.ys[r + 1] - grid.ys[r]).max(6.0) * TWIP;
            table_rows.push(TableRow::new(row_cells).row_height(height).height_rule(HeightRule::AtLeast));
        }
        let indent = ((grid.xs[0] - text_left) * TWIP) as i32;
        let table = Table::new(table_rows).set_grid(widths).indent(indent).layout(TableLayoutType::Fixed);
        report.tables += 1;
        blocks.push((grid.top(), *grid.ys.last().unwrap(), Block::Table(table)));
    }

    // Pictures.
    for image in &content.images {
        // Skip full-page backgrounds behind real text; they are decoration.
        if image.width > content.width * 0.9 && image.height > content.height * 0.9 && content.char_count > 40 {
            continue;
        }
        let max_w = text_width;
        let k = if image.width > max_w { max_w / image.width } else { 1.0 };
        let pic = pic_inline(image.png.clone(), image.px, image.width * k, image.height * k);
        let mut p = Paragraph::new().add_run(Run::new().add_image(pic));
        let indent = ((image.x0 - text_left).max(0.0) * TWIP) as i32;
        if indent > 0 && image.width * k + image.x0 - text_left <= text_width + 4.0 {
            p = p.indent(Some(indent), None, None, None);
        }
        report.images += 1;
        blocks.push((image.top, image.top + image.height * k, Block::Spaced(p, LineSpacing::new().line_rule(LineSpacingType::Auto).line(240).after(0))));
    }

    // Paragraphs from the remaining lines.
    let free: Vec<&Line> = content.lines.iter().enumerate().filter(|(i, _)| !in_table[*i]).map(|(_, l)| l).collect();
    for (paragraph, spacing, top, bottom) in group_paragraphs_with_layout(&free, text_left, text_right) {
        report.paragraphs += 1;
        blocks.push((top, bottom, Block::Spaced(paragraph, spacing)));
    }
    blocks.sort_by(|a, b| a.0.total_cmp(&b.0));
    blocks
}

/// Groups lines inside a table cell into simple paragraphs.
fn group_paragraphs(lines: &[&Line], left: f32, right: f32) -> Vec<(Paragraph, f32)> {
    let mut out = Vec::new();
    let mut current: Vec<&Line> = Vec::new();
    for line in lines {
        if let Some(prev) = current.last() {
            let gap = line.top - prev.bottom;
            let same_row = (line.center_y() - prev.center_y()).abs() < line.size * 0.5;
            if same_row || gap > line.size * 0.9 || (prev.x1 < right - prev.size * 6.0 && !same_row) {
                out.push(finish_paragraph(&current, left, right, false));
                current.clear();
            }
        }
        current.push(line);
    }
    if !current.is_empty() {
        out.push(finish_paragraph(&current, left, right, false));
    }
    out
}

/// Groups free-flowing lines into paragraphs with spacing, indentation and alignment.
fn group_paragraphs_with_layout(lines: &[&Line], left: f32, right: f32) -> Vec<(Paragraph, LineSpacing, f32, f32)> {
    let mut out: Vec<(Paragraph, LineSpacing, f32, f32)> = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        // Lines sharing a row become one tabbed paragraph.
        let mut row = vec![lines[i]];
        while i + row.len() < lines.len() && (lines[i + row.len()].center_y() - lines[i].center_y()).abs() < lines[i].size.min(lines[i + row.len()].size) * 0.45 {
            row.push(lines[i + row.len()]);
        }
        if row.len() > 1 {
            let mut p = Paragraph::new();
            for (k, line) in row.iter().enumerate() {
                if k > 0 {
                    p = p.add_tab(Tab::new().val(TabValueType::Left).pos(((line.x0 - left).max(0.0) * TWIP) as usize)).add_run(Run::new().add_tab());
                }
                for run in &line.runs {
                    p = p.add_run(run_for(&run.text, &run.style));
                }
            }
            let indent = ((row[0].x0 - left).max(0.0) * TWIP) as i32;
            if indent > 20 {
                p = p.indent(Some(indent), None, None, None);
            }
            let bottom = row.iter().map(|l| l.bottom).fold(f32::MIN, f32::max);
            out.push((p, LineSpacing::new().after(0), row[0].top, bottom));
            i += row.len();
            continue;
        }

        let mut group = vec![lines[i]];
        let mut j = i + 1;
        while j < lines.len() {
            let prev = *group.last().unwrap();
            let line = lines[j];
            if j + 1 < lines.len() && (lines[j + 1].center_y() - line.center_y()).abs() < line.size * 0.45 {
                break; // next row is tabbed
            }
            let gap = line.top - prev.bottom;
            let size_ok = (line.size - prev.size).abs() < 0.9;
            let gap_ok = gap < prev.size * 0.75 && gap > -prev.size * 0.3;
            let left_ok = (line.x0 - group[0].x0).abs() < prev.size * 4.0 || (group.len() == 1 && line.x0 < group[0].x0 && group[0].x0 - line.x0 < prev.size * 4.0);
            let prev_full = prev.x1 > right - prev.size * 5.0 || group.len() > 1 && (prev.x1 - group[group.len() - 2].x1).abs() < prev.size * 2.0;
            let bullet = line.text().trim_start().starts_with(['•', '◦', '▪', '●', '■', '–']) || starts_with_number_marker(&line.text());
            if !(size_ok && gap_ok && left_ok && prev_full) || bullet {
                break;
            }
            group.push(line);
            j += 1;
        }
        let (p, top) = finish_paragraph(&group, left, right, true);
        out.push((p, line_spacing_for(&group).after(0), top, group.last().unwrap().bottom));
        i = j;
    }
    out
}

fn starts_with_number_marker(text: &str) -> bool {
    let t = text.trim_start();
    let digits: String = t.chars().take_while(|c| c.is_ascii_digit()).collect();
    !digits.is_empty() && digits.len() <= 3 && t[digits.len()..].starts_with(['.', ')']) && t[digits.len() + 1..].starts_with(' ')
}

fn line_spacing_for(group: &[&Line]) -> LineSpacing {
    if group.len() < 2 {
        return LineSpacing::new().line_rule(LineSpacingType::Auto).line(240);
    }
    let pitches: Vec<f32> = group.windows(2).map(|w| w[1].bottom - w[0].bottom).collect();
    let pitch = pitches.iter().sum::<f32>() / pitches.len() as f32;
    let size = group[0].size.max(1.0);
    let ratio = (pitch / (size * 1.15)).clamp(1.0, 2.2);
    LineSpacing::new().line_rule(LineSpacingType::Auto).line((240.0 * ratio) as i32)
}

fn finish_paragraph(group: &[&Line], left: f32, right: f32, detect_alignment: bool) -> (Paragraph, f32) {
    let mut runs: Vec<RunText> = Vec::new();
    for (k, line) in group.iter().enumerate() {
        for (r, run) in line.runs.iter().enumerate() {
            let mut text = run.text.clone();
            if k > 0 && r == 0 {
                // Join wrapped lines; drop a hyphen used for line-end word breaks.
                if let Some(prev) = runs.last_mut() {
                    if prev.text.ends_with('-') && !prev.text.ends_with(" -") && text.chars().next().map(|c| c.is_lowercase()).unwrap_or(false) {
                        prev.text.pop();
                    } else if !prev.text.ends_with(' ') {
                        text.insert(0, ' ');
                    }
                }
            }
            match runs.last_mut() {
                Some(last) if last.style == run.style => last.text.push_str(&text),
                _ => runs.push(RunText { text, style: run.style.clone() }),
            }
        }
    }
    let mut p = paragraph_from_runs(&runs);
    let first = group[0];
    let body_left = if group.len() > 1 { group[1..].iter().map(|l| l.x0).fold(f32::MAX, f32::min) } else { first.x0 };
    let width = (right - left).max(1.0);
    if detect_alignment {
        let center_page = (left + right) / 2.0;
        let centered = group.iter().all(|l| ((l.x0 + l.x1) / 2.0 - center_page).abs() < 6.0) && first.x0 > left + 18.0;
        let right_aligned = !centered && group.iter().all(|l| (l.x1 - right).abs() < 6.0) && first.x0 > left + width * 0.3;
        let justified = !centered && group.len() > 2 && group[..group.len() - 1].iter().all(|l| (l.x1 - right).abs() < 4.0);
        if centered {
            return (p.align(AlignmentType::Center), first.top);
        }
        if right_aligned {
            return (p.align(AlignmentType::Right), first.top);
        }
        if justified {
            p = p.align(AlignmentType::Both);
        }
    }
    let indent_left = ((body_left - left).max(0.0) * TWIP) as i32;
    let first_line = ((first.x0 - body_left) * TWIP) as i32;
    if indent_left > 20 || first_line.abs() > 20 {
        let special = if first_line > 20 {
            Some(SpecialIndentType::FirstLine(first_line))
        } else if first_line < -20 {
            Some(SpecialIndentType::Hanging(-first_line))
        } else {
            None
        };
        p = p.indent(Some(indent_left.max(0)), special, None, None);
    }
    (p, first.top)
}

fn render_png(page: &PdfPage, dpi: f32) -> Result<(Vec<u8>, (u32, u32))> {
    let img = super::render::render_page_scaled(page, dpi / 72.0, 0)?;
    let dims = img.dimensions();
    let mut png = Vec::new();
    DynamicImage::ImageRgba8(img).to_rgb8().write_to(&mut Cursor::new(&mut png), image::ImageFormat::Png)?;
    Ok((png, dims))
}

/// Renders a page with all text objects removed (graphics only), used as the layout-mode background.
fn render_without_text(bytes: &[u8], index: usize, dpi: f32) -> Result<(Vec<u8>, (u32, u32))> {
    let doc = crate::engine::load(bytes, None)?;
    let mut page = doc.pages().get(index as PdfPageIndex).map_err(|e| anyhow!("{e:?}"))?;
    let count = page.objects().len();
    for i in (0..count).rev() {
        let is_text = page.objects().get(i).map(|o| o.object_type() == PdfPageObjectType::Text).unwrap_or(false);
        if is_text {
            let _ = page.objects_mut().remove_object_at_index(i);
        }
    }
    render_png(&page, dpi)
}

pub fn convert(pdf_bytes: &[u8], options: &WordOptions, mut progress: impl FnMut(&str)) -> Result<(Vec<u8>, WordReport)> {
    let doc = crate::engine::load(pdf_bytes, None)?;
    let total = doc.pages().len() as usize;
    if total == 0 {
        return Err(anyhow!("The PDF has no pages."));
    }
    let mut report = WordReport { pages: total, ..Default::default() };
    let ocr_ready = options.ocr && crate::ocr::available();
    if options.ocr && !ocr_ready && matches!(options.mode, WordMode::Auto | WordMode::Editable) {
        report.warnings.push("OCR is turned on but Tesseract is not installed, so scanned pages are kept as pictures.".into());
    }

    let first = doc.pages().get(0).map_err(|e| anyhow!("{e:?}"))?;
    let (pw, ph) = PageFrame::of(&first).display_size();
    drop(first);
    let mut docx = Docx::new().page_size((pw * TWIP) as u32, (ph * TWIP) as u32).default_fonts(RunFonts::new().ascii("Calibri").hi_ansi("Calibri").cs("Calibri")).default_size(22);
    if pw > ph {
        docx = docx.page_orient(PageOrientationType::Landscape);
    }

    let mut first_margins: Option<Margins> = None;
    let mut body: Vec<Block> = Vec::new();
    for index in 0..total {
        let page = doc.pages().get(index as PdfPageIndex).map_err(|e| anyhow!("{e:?}"))?;
        let mut page_blocks: Vec<Block> = Vec::new();
        match options.mode {
            WordMode::Visual => {
                progress(&format!("Rendering page {} of {}", index + 1, total));
                let (png, px) = render_png(&page, 150.0)?;
                let (w, h) = PageFrame::of(&page).display_size();
                page_blocks.push(Block::Paragraph(Paragraph::new().add_run(Run::new().add_image(pic_inline(png, px, w, h)))));
                report.picture_pages += 1;
            }
            WordMode::Layout => {
                progress(&format!("Reconstructing layout · page {} of {}", index + 1, total));
                let content = extract_page(&doc, &page);
                let (bg, px) = render_without_text(pdf_bytes, index, 150.0)?;
                let background = Pic::new_with_dimensions(bg, px.0, px.1)
                    .size((content.width * EMU_PER_PT) as u32, (content.height * EMU_PER_PT) as u32)
                    .floating()
                    .overlapping()
                    .relative_from_h(RelativeFromHType::Page)
                    .relative_from_v(RelativeFromVType::Page)
                    .position_h(DrawingPosition::Offset(0))
                    .position_v(DrawingPosition::Offset(0));
                page_blocks.push(Block::Paragraph(Paragraph::new().add_run(Run::new().add_image(background))));
                if content.char_count == 0 {
                    report.pages_without_text += 1;
                }
                for line in &content.lines {
                    let width = ((line.x1 - line.x0) * 1.06 + line.size).min(content.width - line.x0) * TWIP;
                    let mut p = paragraph_from_runs(&line.runs)
                        .frame_x((line.x0 * TWIP) as i32)
                        .frame_y((line.top * TWIP) as i32)
                        .frame_width(width.max(40.0) as u32)
                        .h_anchor("page")
                        .v_anchor("page")
                        .wrap("none");
                    p = p.line_spacing(LineSpacing::new().before(0).after(0).line_rule(LineSpacingType::Exact).line(((line.bottom - line.top).max(line.size) * TWIP) as i32));
                    page_blocks.push(Block::Paragraph(p));
                    report.paragraphs += 1;
                }
            }
            WordMode::Auto | WordMode::Editable => {
                progress(&format!("Reconstructing page {} of {}", index + 1, total));
                let content = extract_page(&doc, &page);
                let margins = page_margins(&content);
                let scanned = content.char_count < 12;
                if scanned {
                    report.pages_without_text += 1;
                    if ocr_ready {
                        progress(&format!("OCR · page {} of {}", index + 1, total));
                        let picture = super::render::render_page_scaled(&page, 300.0 / 72.0, 0)?;
                        match crate::ocr::recognize(&DynamicImage::ImageRgba8(picture), &options.ocr_language) {
                            Ok(text) if !text.trim().is_empty() => {
                                for block in text.split("\n\n") {
                                    let joined = block.lines().map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>().join(" ");
                                    if !joined.is_empty() {
                                        page_blocks.push(Block::Paragraph(Paragraph::new().add_run(Run::new().add_text(joined).size(22)).line_spacing(LineSpacing::new().after(120))));
                                        report.paragraphs += 1;
                                    }
                                }
                                report.ocr_pages += 1;
                            }
                            Ok(_) => report.warnings.push(format!("Page {}: OCR found no text.", index + 1)),
                            Err(error) => report.warnings.push(format!("Page {}: {error}", index + 1)),
                        }
                    }
                    if page_blocks.is_empty() {
                        let (png, px) = render_png(&page, 150.0)?;
                        let w = content.width - margins.left - margins.right;
                        let h = w * px.1 as f32 / px.0.max(1) as f32;
                        let max_h = content.height - margins.top - margins.bottom;
                        let (w, h) = if h > max_h { (w * max_h / h, max_h) } else { (w, h) };
                        page_blocks.push(Block::Paragraph(Paragraph::new().add_run(Run::new().add_image(pic_inline(png, px, w, h)))));
                        report.picture_pages += 1;
                    }
                } else {
                    // Recreate vertical rhythm: each block gets the gap above it as "space before".
                    let mut previous_bottom = margins.top;
                    for (top, bottom, block) in editable_blocks(&content, &margins, &mut report) {
                        let gap = (top - previous_bottom).max(0.0);
                        match block {
                            Block::Spaced(p, spacing) => {
                                let before = ((gap - 2.0).max(0.0) * TWIP).min(4000.0) as u32;
                                page_blocks.push(Block::Paragraph(p.line_spacing(spacing.before(before))));
                            }
                            Block::Table(t) => {
                                if gap > 4.0 {
                                    page_blocks.push(Block::Paragraph(
                                        Paragraph::new().line_spacing(LineSpacing::new().before(0).after(0).line_rule(LineSpacingType::Exact).line(((gap - 2.0).min(200.0) * TWIP) as i32)),
                                    ));
                                }
                                page_blocks.push(Block::Table(t));
                            }
                            other => page_blocks.push(other),
                        }
                        previous_bottom = previous_bottom.max(bottom);
                    }
                }
                if first_margins.is_none() {
                    first_margins = Some(margins);
                }
            }
        }
        if index > 0 {
            // Start every PDF page on a new Word page.
            body.push(Block::Paragraph(Paragraph::new().add_run(Run::new().add_break(BreakType::Page)).line_spacing(LineSpacing::new().before(0).after(0).line_rule(LineSpacingType::Exact).line(20))));
        }
        body.extend(page_blocks);
    }

    let margins = match options.mode {
        WordMode::Visual | WordMode::Layout => Margins { left: 0.0, right: 0.0, top: 0.0, bottom: 0.0 },
        _ => first_margins.unwrap_or(Margins { left: 72.0, right: 72.0, top: 72.0, bottom: 72.0 }),
    };
    docx = docx.page_margin(
        PageMargin::new().left((margins.left * TWIP) as i32).right((margins.right * TWIP) as i32).top((margins.top * TWIP) as i32).bottom((margins.bottom * TWIP) as i32).header(360).footer(360),
    );
    for block in body {
        docx = match block {
            Block::Paragraph(p) => docx.add_paragraph(p),
            Block::Spaced(p, spacing) => docx.add_paragraph(p.line_spacing(spacing)),
            Block::Table(t) => docx.add_table(t).add_paragraph(Paragraph::new().line_spacing(LineSpacing::new().before(0).after(0).line_rule(LineSpacingType::Exact).line(20))),
        };
    }
    progress("Writing Word document");
    let mut buffer = Cursor::new(Vec::new());
    docx.build().pack(&mut buffer).map_err(|e| anyhow!("Writing the Word file failed: {e}"))?;
    let mut bytes = buffer.into_inner();
    if options.mode == WordMode::Layout {
        bytes = mark_backgrounds_behind_text(&bytes)?;
    }
    // Validate the package opens as a zip with a main document part.
    let mut archive = zip::ZipArchive::new(Cursor::new(&bytes)).map_err(|e| anyhow!("The Word package is invalid: {e}"))?;
    archive.by_name("word/document.xml").map_err(|_| anyhow!("The Word package has no document part."))?;
    Ok((bytes, report))
}

/// docx-rs always writes `behindDoc="0"`; page backgrounds must sit behind the positioned text.
fn mark_backgrounds_behind_text(bytes: &[u8]) -> Result<Vec<u8>> {
    let mut input = zip::ZipArchive::new(Cursor::new(bytes))?;
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options: zip::write::SimpleFileOptions = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    for i in 0..input.len() {
        let mut file = input.by_index(i)?;
        let name = file.name().map(|n| n.to_string()).unwrap_or_default();
        let mut data = Vec::new();
        file.read_to_end(&mut data)?;
        if name == "word/document.xml" {
            let text = String::from_utf8_lossy(&data).replace("behindDoc=\"0\"", "behindDoc=\"1\"");
            data = text.into_bytes();
        }
        out.start_file(name, options)?;
        out.write_all(&data)?;
    }
    Ok(out.finish()?.into_inner())
}

/// Extracts all text of a PDF (used for quick checks and tests).
pub fn plain_text(pdf_bytes: &[u8]) -> Result<String> {
    let doc = crate::engine::load(pdf_bytes, None)?;
    let mut out = String::new();
    for page in doc.pages().iter() {
        // `PdfPageText::all()` clips to the rotated page size, so collect characters individually.
        if let Ok(text) = page.text() {
            for ch in text.chars().iter() {
                if let Some(c) = ch.unicode_char() {
                    out.push(c);
                }
            }
            out.push('\n');
        }
    }
    Ok(out)
}
