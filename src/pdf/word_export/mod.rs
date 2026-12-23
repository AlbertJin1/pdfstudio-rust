//! PDF → Word (.docx).
//!
//! * **Editable** rebuilds the document: headings, paragraphs with their fonts, spacing and alignment, lists, tables
//!   with merged cells, borders and shading, coloured boxes, columns, headers and footers with page numbers, links
//!   and pictures.
//! * **Layout** keeps the page look: a background picture of each page's graphics (text removed) behind
//!   editable, absolutely positioned text frames.
//! * **Visual** inserts each page as a picture (pixel-faithful, not editable).
//! * **Auto** uses Editable and falls back to OCR (when Tesseract is installed) or a page picture for pages
//!   that have no selectable text.

mod docx;
mod layout;
mod page;

use std::collections::HashMap;

use anyhow::{Result, anyhow};
use image::DynamicImage;
use pdfium_render::prelude::*;

use docx::{Doc, Section};
use layout::{Block, Context, Float, Items, Para, Piece};
use page::{Area, Line, Look, Page, Picture, Target};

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
            WordMode::Auto => "Rebuilds the document in Word; scanned pages use OCR or stay a picture.",
            WordMode::Editable => "Real headings, lists, tables, columns, headers and footers. Best for editing.",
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

/// Renders a page with all text objects removed (graphics only).
fn without_text(doc: &PdfDocument, index: usize, scale: f32) -> Result<image::RgbaImage> {
    let mut page = doc.pages().get(index as PdfPageIndex).map_err(|e| anyhow!("{e:?}"))?;
    // Written back once per change otherwise, which takes seconds on a full page.
    page.set_content_regeneration_strategy(PdfPageContentRegenerationStrategy::Manual);
    for i in (0..page.objects().len()).rev() {
        if page.objects().get(i).is_ok_and(|o| o.object_type() == PdfPageObjectType::Text) {
            let _ = page.objects_mut().remove_object_at_index(i);
        }
    }
    super::render::render_page_scaled(&page, scale, 0)
}

fn picture(img: image::RgbaImage, area: Area, behind: bool) -> Result<Picture> {
    let (bytes, jpeg) = page::encode(DynamicImage::ImageRgba8(img)).ok_or_else(|| anyhow!("A page picture could not be saved."))?;
    Ok(Picture { area, bytes: bytes.into(), jpeg, behind })
}

// ---------------------------------------------------------------------------------------------------------
// Headers and footers

/// Numbers in a line, as (first character, length, value).
fn numbers(line: &Line) -> Vec<(usize, usize, usize)> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < line.glyphs.len() {
        let len = line.glyphs[i..].iter().take_while(|g| g.ch.is_ascii_digit()).count();
        if (1..5).contains(&len) {
            let text: String = line.glyphs[i..i + len].iter().map(|g| g.ch).collect();
            out.push((i, len, text.parse().unwrap_or(0)));
        }
        i += len.max(1);
    }
    out
}

/// Stands for the page number and the number of pages inside header text.
const PAGE: char = '\u{E000}';
const PAGES: char = '\u{E001}';

struct Margins {
    /// What repeats at the top and at the bottom, and where the body ends and starts.
    parts: [Items; 2],
    key: [String; 2],
}

/// Takes what repeats at the top and bottom of the pages out of them.
fn take_margins(pages: &mut [Page]) -> (Vec<Margins>, i64) {
    let count = pages.len();
    let zone = |p: &Page, y: f32, side: usize| if side == 0 { y < 0.13 * p.height } else { y > 0.87 * p.height };
    // How far the printed page number is from the position of the page.
    let mut votes: HashMap<i64, usize> = HashMap::new();
    for (i, page) in pages.iter().enumerate() {
        let mut seen: Vec<i64> = page.lines.iter().filter(|l| zone(page, l.base, 0) || zone(page, l.base, 1)).flat_map(numbers).map(|n| n.2 as i64 - i as i64 - 1).collect();
        seen.sort();
        seen.dedup();
        seen.into_iter().for_each(|d| *votes.entry(d).or_default() += 1);
    }
    let offset = votes.into_iter().filter(|(d, n)| *n >= 2.max(count / 2) && *d > -(count as i64) && d.abs() < 5000).max_by_key(|(d, n)| (*n, -d.abs())).map(|(d, _)| d);
    let template = |line: &Line, index: usize| {
        let mut line = line.clone();
        let mut offset_by = 0;
        for (at, len, value) in numbers(&line.clone()) {
            let before: String = line.glyphs[..at - offset_by].iter().map(|g| g.ch).collect();
            let of = before.trim_end().to_lowercase();
            let mark = if value == count && count > 1 && (of.ends_with("of") || of.ends_with('/')) {
                PAGES
            } else if offset.is_some_and(|d| value as i64 == index as i64 + 1 + d) {
                PAGE
            } else {
                continue;
            };
            let at = at - offset_by;
            let end = line.glyphs[at + len - 1].x1;
            line.glyphs[at].ch = mark;
            line.glyphs[at].x1 = end;
            line.glyphs.drain(at + 1..at + len);
            offset_by += len - 1;
        }
        line
    };
    let key = |p: &Page, l: &Line, side: usize| {
        let y = if side == 0 { l.base } else { p.height - l.base };
        (side, l.text(), (y / 3.0).round() as i32)
    };
    let mut repeated: HashMap<(usize, String, i32), usize> = HashMap::new();
    let marked: Vec<[Vec<Line>; 2]> = pages.iter().enumerate().map(|(i, p)| [0, 1].map(|side| p.lines.iter().filter(|l| zone(p, l.base, side)).map(|l| template(l, i)).collect())).collect();
    for (page, sides) in pages.iter().zip(&marked) {
        for (side, lines) in sides.iter().enumerate() {
            for line in lines {
                *repeated.entry(key(page, line, side)).or_default() += 1;
            }
        }
    }
    let enough = |k: &(usize, String, i32)| {
        let n = [-1, 0, 1].iter().map(|d| repeated.get(&(k.0, k.1.clone(), k.2 + d)).copied().unwrap_or(0)).sum::<usize>();
        n >= 3 || n == 2 && count <= 4 && (k.0 == 1 || k.1.contains(PAGE))
    };
    let out = pages
        .iter_mut()
        .zip(marked)
        .map(|(page, sides)| {
            let mut parts = [Items::default(), Items::default()];
            let mut keys = [String::new(), String::new()];
            for (side, lines) in sides.into_iter().enumerate() {
                let mut lines: Vec<Line> = lines.into_iter().filter(|l| enough(&key(page, l, side))).collect();
                // Only what no other text comes before.
                let edge = |l: &Line| if side == 0 { l.base } else { -l.base };
                // Whole rows only: a bullet at the same place of several pages is no footer.
                let row = |all: &[Line], y: f32| all.iter().filter(|l| (l.base - y).abs() < 0.5).count();
                let kept: Vec<f32> = lines.iter().map(|l| l.base).filter(|y| row(&lines, *y) == row(&page.lines, *y)).collect();
                lines.retain(|l| kept.contains(&l.base));
                let body = page.lines.iter().filter(|l| !kept.iter().any(|b| (b - l.base).abs() < 0.5)).map(edge).fold(f32::MAX, f32::min);
                lines.retain(|l| edge(l) < body);
                if lines.is_empty() {
                    continue;
                }
                let bases: Vec<f32> = lines.iter().map(|l| l.base).collect();
                let height = page.height;
                let in_zone = |y: f32| if side == 0 { y < 0.13 * height } else { y > 0.87 * height };
                page.lines.retain(|l| !(in_zone(l.base) && bases.iter().any(|b| (b - l.base).abs() < 0.5)));
                let limit = lines.iter().map(|l| if side == 0 { l.bottom() } else { l.top() }).reduce(|a, b| if side == 0 { a.max(b) } else { a.min(b) }).unwrap();
                let next = page.lines.iter().map(|l| if side == 0 { l.top() } else { l.bottom() }).reduce(|a, b| if side == 0 { a.min(b) } else { a.max(b) }).unwrap_or(limit);
                let near = |y0: f32, y1: f32| if side == 0 { y1 < (limit + 14.0).min(next + 1.0) } else { y0 > (limit - 14.0).max(next - 1.0) };
                let mut items = Items { lines, ..Default::default() };
                let rules = std::mem::take(&mut page.rules);
                (items.rules, page.rules) = rules.into_iter().partition(|r| r.horizontal && near(r.at, r.at));
                let fills = std::mem::take(&mut page.fills);
                (items.fills, page.fills) = fills.into_iter().partition(|f| near(f.area[1], f.area[3]));
                let pictures = std::mem::take(&mut page.pictures);
                (items.pictures, page.pictures) = pictures.into_iter().partition(|p| near(p.area[1], p.area[3]));
                keys[side] = items.lines.iter().map(|l| format!("{}@{:.0},{:.0};", l.text(), l.x0 / 3.0, l.base / 3.0)).collect::<String>() + &format!("{}/{}/{}", items.rules.len(), items.fills.len(), items.pictures.len());
                // Right aligned page numbers move with their width.
                if items.lines.iter().any(|l| l.text().contains([PAGE, PAGES])) {
                    keys[side] = items.lines.iter().map(|l| format!("{}@{:.0};", l.text(), l.base / 3.0)).collect::<String>() + &format!("{}/{}/{}", items.rules.len(), items.fills.len(), items.pictures.len());
                }
                parts[side] = items;
            }
            Margins { parts, key: keys }
        })
        .collect();
    (out, offset.unwrap_or(0))
}

/// Replaces the marks for page numbers by fields.
fn number_fields(blocks: &mut [Block]) {
    for block in blocks {
        match block {
            Block::Para(p) => {
                let mut out = Vec::new();
                for piece in std::mem::take(&mut p.pieces) {
                    let Piece::Text(text, look, off) = piece else {
                        out.push(piece);
                        continue;
                    };
                    let mut rest = String::new();
                    for c in text.chars() {
                        if c == PAGE || c == PAGES {
                            if !rest.is_empty() {
                                out.push(Piece::Text(std::mem::take(&mut rest), look.clone(), off));
                            }
                            out.push(if c == PAGE { Piece::PageNumber(look.clone()) } else { Piece::PageCount(look.clone()) });
                        } else {
                            rest.push(c);
                        }
                    }
                    if !rest.is_empty() {
                        out.push(Piece::Text(rest, look, off));
                    }
                }
                p.pieces = out;
            }
            Block::Table(t) => t.rows.iter_mut().flat_map(|r| &mut r.cells).for_each(|c| number_fields(&mut c.blocks)),
        }
    }
}

// ---------------------------------------------------------------------------------------------------------
// Pages

fn each_look(page: &mut Page, change: impl Fn(&mut Look)) {
    page.lines.iter_mut().chain(page.turned.iter_mut().map(|t| &mut t.0)).flat_map(|l| &mut l.glyphs).for_each(|g| change(&mut g.look));
}

/// First paragraph of some blocks, which anchors floating things; one is added in front of a table.
fn first_para(blocks: &mut Vec<Block>) -> &mut Para {
    if !matches!(blocks.first(), Some(Block::Para(_))) {
        blocks.insert(0, Block::Para(Para::spacer(1.0)));
    }
    match &mut blocks[0] {
        Block::Para(p) => p,
        Block::Table(_) => unreachable!(),
    }
}

/// Marks headings by their size against the body text.
fn mark_headings(sections: &mut [Section]) {
    fn each(sections: &mut [Section], act: &mut dyn FnMut(&mut Para)) {
        for block in sections.iter_mut().flat_map(|s| &mut s.blocks) {
            if let Block::Para(p) = block {
                act(p);
            }
        }
    }
    let mut weight: HashMap<i32, usize> = HashMap::new();
    let mut tables: Vec<Vec<Block>> = Vec::new();
    each(sections, &mut |p| *weight.entry((p.size * 2.0) as i32).or_default() += p.letters);
    for section in sections.iter() {
        tables.extend(section.blocks.iter().filter_map(|b| if let Block::Table(t) = b { Some(t.rows.iter().flat_map(|r| &r.cells).flat_map(|c| c.blocks.clone()).collect()) } else { None }));
    }
    for p in tables.iter().flatten().filter_map(|b| if let Block::Para(p) = b { Some(p) } else { None }) {
        *weight.entry((p.size * 2.0) as i32).or_default() += p.letters;
    }
    let Some(body) = weight.iter().max_by_key(|(_, n)| **n).map(|(s, _)| *s) else { return };
    let fits = |p: &Para| p.letters > 1 && p.letters < 160 && p.list.is_none() && p.tabs.is_empty();
    let mut sizes: Vec<i32> = Vec::new();
    each(sections, &mut |p| {
        let size = (p.size * 2.0) as i32;
        if fits(p) && size as f32 > 1.12 * body as f32 && !sizes.contains(&size) {
            sizes.push(size);
        }
    });
    sizes.sort_by_key(|s| -s);
    each(sections, &mut |p| {
        let size = (p.size * 2.0) as i32;
        if !fits(p) {
            return;
        }
        if let Some(i) = sizes.iter().position(|s| *s == size) {
            p.heading = (i + 1).min(6) as u8;
        } else if p.bold && size >= body && p.letters < 90 && !sizes.is_empty() {
            p.heading = (sizes.len() + 1).min(6) as u8;
        }
    });
}

/// Rough number of words on the page that are really letters: fonts without a usable encoding give junk.
fn readable(page: &Page) -> bool {
    let text = || page.lines.iter().chain(page.turned.iter().map(|t| &t.0)).flat_map(|l| &l.glyphs);
    let all = text().filter(|g| !g.ch.is_whitespace()).count();
    let junk = text().filter(|g| matches!(g.ch as u32, 0xE000..=0xF8FF | 0xFFFD | 0..=31)).count();
    // A scan can carry a stray stamp or number; a page without a large picture has just little text.
    let scan = page.pictures.iter().any(|p| (p.area[2] - p.area[0]) * (p.area[3] - p.area[1]) > page.width * page.height * 0.5);
    all >= if scan { 12 } else { 1 } && junk * 3 < all
}

pub fn convert(pdf_bytes: &[u8], options: &WordOptions, mut progress: impl FnMut(&str)) -> Result<(Vec<u8>, WordReport)> {
    let doc = crate::engine::load(pdf_bytes, None)?;
    // A second copy, whose pages lose their text for the pictures behind it.
    let bare = crate::engine::load(pdf_bytes, None)?;
    let total = doc.pages().len() as usize;
    if total == 0 {
        return Err(anyhow!("The PDF has no pages."));
    }
    let mut report = WordReport { pages: total, ..Default::default() };
    let rebuild = matches!(options.mode, WordMode::Auto | WordMode::Editable);
    let ocr_ready = options.ocr && crate::ocr::available();
    let mut ctx = Context::default();
    let mut pages: Vec<Page> = Vec::new();
    // Pages that become something other than rebuilt text.
    let mut special: HashMap<usize, Vec<Block>> = HashMap::new();

    for index in 0..total {
        let page = doc.pages().get(index as PdfPageIndex).map_err(|e| anyhow!("{e:?}"))?;
        let (w, h) = PageFrame::of(&page).display_size();
        let empty = || Page { width: w, height: h, lines: Vec::new(), turned: Vec::new(), rules: Vec::new(), fills: Vec::new(), pictures: Vec::new(), links: Vec::new(), letters: 0 };
        let full = |scale: f32| -> Result<Block> {
            let mut p = Para::spacer(1.0);
            p.floats.push(Float::Picture(picture(super::render::render_page_scaled(&page, scale, 0)?, [0.0, 0.0, w, h], true)?));
            Ok(Block::Para(p))
        };
        if options.mode == WordMode::Visual {
            progress(&format!("Rendering page {} of {}", index + 1, total));
            special.insert(index, vec![full(200.0 / 72.0)?]);
            report.picture_pages += 1;
            pages.push(empty());
            continue;
        }
        progress(&format!("Reading page {} of {}", index + 1, total));
        let mut content = page::read(&doc, &page, || without_text(&bare, index, 200.0 / 72.0));
        // Links of the page become links of the document.
        let base = ctx.links.len();
        ctx.links.extend(content.links.drain(..));
        each_look(&mut content, |l| l.link += if l.link > 0 { base } else { 0 });
        if options.mode == WordMode::Layout {
            if content.letters == 0 {
                report.pages_without_text += 1;
            }
            let mut blocks = Vec::new();
            let mut first = Para::spacer(1.0);
            first.floats.push(Float::Picture(picture(without_text(&bare, index, 200.0 / 72.0)?, [0.0, 0.0, w, h], true)?));
            first.floats.extend(content.turned.drain(..).map(|(line, angle)| Float::Text { line, angle, behind: false }));
            blocks.push(Block::Para(first));
            for line in std::mem::take(&mut content.lines) {
                blocks.push(Block::Para(ctx.framed(line, w)));
                report.paragraphs += 1;
            }
            special.insert(index, blocks);
            pages.push(empty());
            continue;
        }
        if !readable(&content) {
            // A scan, a drawing or a font whose letters are unknown.
            let few = content.letters < 12;
            if few {
                report.pages_without_text += 1;
            }
            let covers = |p: &Picture| (p.area[2] - p.area[0]) * (p.area[3] - p.area[1]) > 0.5 * w * h;
            let mut blocks = Vec::new();
            if ocr_ready && (!few || content.pictures.iter().any(covers)) {
                progress(&format!("OCR · page {} of {}", index + 1, total));
                let image = super::render::render_page_scaled(&page, 300.0 / 72.0, 0)?;
                match crate::ocr::recognize(&DynamicImage::ImageRgba8(image), &options.ocr_language) {
                    Ok(text) if !text.trim().is_empty() => {
                        for block in text.split("\n\n") {
                            let joined = block.lines().map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>().join(" ");
                            if !joined.is_empty() {
                                let look = Look { font: "Calibri".into(), size: 11.0, bold: false, italic: false, color: [0, 0, 0], underline: false, strike: false, shade: None, raised: 0, link: 0 };
                                blocks.push(Block::Para(Para { pieces: vec![Piece::Text(joined, look, 0.0)], after: 8.0, line: 1.08, ..Default::default() }));
                                report.paragraphs += 1;
                            }
                        }
                        report.ocr_pages += 1;
                    }
                    Ok(_) => report.warnings.push(format!("Page {}: OCR found no text.", index + 1)),
                    Err(error) => report.warnings.push(format!("Page {}: {error}", index + 1)),
                }
            }
            let nothing = content.letters == 0 && content.pictures.is_empty() && content.rules.is_empty() && content.fills.is_empty();
            if blocks.is_empty() && !nothing && (!few || content.letters == 0) {
                if options.ocr && !ocr_ready && report.warnings.is_empty() {
                    report.warnings.push("Pages without text are kept as pictures. Install Tesseract to turn scans into text.".into());
                }
                blocks.push(full(200.0 / 72.0)?);
                report.picture_pages += 1;
            }
            if !blocks.is_empty() || nothing {
                if blocks.is_empty() {
                    blocks.push(Block::Para(Para::spacer(1.0)));
                }
                special.insert(index, blocks);
                pages.push(empty());
                continue;
            }
        }
        for line in &content.lines {
            for word in line.text().split_whitespace() {
                let word = word.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase();
                if word.len() > 3 && !ctx.words.contains(&word) {
                    ctx.words.insert(word);
                }
            }
        }
        pages.push(content);
    }

    progress("Rebuilding the document");
    let (mut margins, offset) = if rebuild { take_margins(&mut pages) } else { (Vec::new(), 0) };

    // The same margins for all pages of one size, taken from where their text stands.
    let size = |p: &Page| (p.width.round() as i32, p.height.round() as i32);
    let mut body: HashMap<(i32, i32), Area> = HashMap::new();
    let extent = |p: &Page| -> Option<Area> {
        let lines = p.lines.iter().map(|l| [l.x0, l.base - 0.95 * l.size, l.x1, l.bottom()]);
        let near = |a: &Area| a[2] - a[0] < 0.92 * p.width;
        let boxes = p.fills.iter().filter(|f| f.color != [255; 3]).map(|f| f.area).chain(p.rules.iter().map(|r| r.area())).chain(p.pictures.iter().map(|p| p.area)).filter(near);
        lines.chain(boxes).reduce(|a, b| page::union(&a, &b))
    };
    for (i, page) in pages.iter().enumerate() {
        if special.contains_key(&i) {
            continue;
        }
        if let Some(a) = extent(page) {
            body.entry(size(page)).and_modify(|b| *b = page::union(b, &a)).or_insert(a);
        }
    }
    let targets: Vec<usize> = ctx.links.iter().filter_map(|t| if let Target::Page(i) = t { Some(*i) } else { None }).collect();
    let mut out = Doc { offset, ..Default::default() };
    for (index, mut page) in pages.into_iter().enumerate() {
        progress(&format!("Rebuilding page {} of {}", index + 1, total));
        let (w, h) = (page.width, page.height);
        let mut blank = Section { size: [w, h], first_of_page: true, ..Default::default() };
        if let Some(mut blocks) = special.remove(&index) {
            let flowing = report.ocr_pages > 0 && blocks.iter().all(|b| matches!(b, Block::Para(p) if p.floats.is_empty() && !p.pieces.is_empty()));
            blank.margins = if flowing { [72.0f32.min(w / 8.0), 64.0f32.min(h / 8.0), 72.0f32.min(w / 8.0), 64.0f32.min(h / 8.0)] } else { [0.0; 4] };
            if targets.contains(&index) {
                first_para(&mut blocks).bookmark = Some(index);
            }
            blank.blocks = blocks;
            out.sections.push(blank);
            continue;
        }
        let area = body.get(&size(&page)).copied().unwrap_or([72.0, 72.0, w - 72.0, h - 72.0]);
        let own = extent(&page).unwrap_or(area);
        // A little room below, so that a page which grows by a line does not break.
        let mut frame = [area[0].max(0.0), area[1].max(0.0), area[2].min(w), h - (h - own[3] - 14.0).clamp(0.0, 72.0)];
        let held = std::mem::replace(&mut margins[index], Margins { parts: Default::default(), key: Default::default() });
        for (side, items) in held.parts.into_iter().enumerate() {
            if items.is_empty() {
                continue;
            }
            let known = out.margins.iter().position(|m| m.key == held.key[side] && m.footer == (side == 1) && m.size == [w, h]);
            let id = known.unwrap_or_else(|| {
                let top = items.lines.iter().map(|l| l.base - 0.95 * l.size).chain(items.pictures.iter().map(|p| p.area[1])).chain(items.fills.iter().map(|f| f.area[1])).fold(f32::MAX, f32::min);
                let bottom = items.lines.iter().map(|l| l.bottom()).chain(items.rules.iter().map(|r| r.at)).chain(items.pictures.iter().map(|p| p.area[3])).fold(0.0, f32::max);
                let edges = items.lines.iter().map(|l| (l.x0, l.x1)).fold((frame[0], frame[2]), |a, l| (a.0.min(l.0), a.1.max(l.1)));
                let mut blocks = ctx.region(items, [frame[0], top, if edges.1 - frame[2] < 4.0 { edges.1 } else { frame[2] }, bottom], None);
                number_fields(&mut blocks);
                let floats = std::mem::take(&mut ctx.floats);
                // The first line starts at the top of the header.
                first_para(&mut blocks).floats = floats;
                if let Some(Block::Table(_)) = blocks.last() {
                    blocks.push(Block::Para(Para::spacer(1.0)));
                }
                let distance = if side == 0 { top } else { (h - top - docx::height(&blocks)).max(0.0) };
                out.margins.push(docx::Margin { key: held.key[side].clone(), footer: side == 1, size: [w, h], blocks, distance, limit: if side == 0 { bottom } else { top } });
                out.margins.len() - 1
            });
            if side == 0 {
                blank.header = Some(id);
                frame[1] = frame[1].max(out.margins[id].limit + 1.0).min(own[1].max(0.0));
            } else {
                blank.footer = Some(id);
                frame[3] = frame[3].min((h - out.margins[id].distance - docx::height(&out.margins[id].blocks) - 0.5).max(own[3]));
            }
        }
        blank.margins = [frame[0], frame[1], w - frame[2], h - frame[3]];

        for (line, angle) in std::mem::take(&mut page.turned) {
            let pale = line.glyphs.iter().all(|g| g.look.color.iter().all(|c| *c > 150));
            ctx.floats.push(Float::Text { line, angle, behind: pale });
        }
        let mut items = Items { lines: page.lines, rules: page.rules, fills: page.fills, pictures: page.pictures };
        let parts = layout::columns(&items, &[frame[0], frame[1], frame[2], frame[3]]);
        let mut y = frame[1];
        let from = out.sections.len();
        for columns in parts {
            let mut section = Section { size: blank.size, margins: blank.margins, header: blank.header, footer: blank.footer, first_of_page: out.sections.len() == from, ..Default::default() };
            let mut lowest = y;
            for (i, col) in columns.iter().enumerate() {
                let piece = items.take_in(&[if i == 0 { -1.0 } else { col[0] - 2.0 }, if out.sections.len() == from { -1.0 } else { col[1] - 2.0 }, columns.get(i + 1).map(|n| n[0] - 2.0).unwrap_or(w + 1.0), if col[3] >= frame[3] - 1.0 { h + 1.0 } else { col[3] + 2.0 }]);
                let mut blocks = ctx.region(piece, [col[0], y, col[2], col[3]], None);
                if i > 0 {
                    let mut stop = Para::spacer(1.0);
                    stop.column_break = true;
                    if let Some(Block::Para(p)) = blocks.first_mut() {
                        p.before = (p.before - 1.0).max(0.0);
                    }
                    section.blocks.push(Block::Para(stop));
                }
                lowest = lowest.max(y + docx::height(&blocks));
                section.blocks.append(&mut blocks);
            }
            if columns.len() > 1 {
                section.margins[0] = columns[0][0];
                section.margins[2] = w - columns[columns.len() - 1][2];
                section.columns = columns.iter().enumerate().map(|(i, c)| (c[2] - c[0], columns.get(i + 1).map(|n| n[0] - c[2]).unwrap_or(0.0))).collect();
            }
            if section.blocks.is_empty() {
                continue;
            }
            y = lowest;
            out.sections.push(section);
        }
        if out.sections.len() == from {
            blank.blocks.push(Block::Para(Para::spacer(1.0)));
            out.sections.push(blank);
        }
        let floats = std::mem::take(&mut ctx.floats);
        let start = &mut out.sections[from].blocks;
        if !floats.is_empty() || targets.contains(&index) {
            let first = first_para(start);
            first.floats.extend(floats);
            first.bookmark = targets.contains(&index).then_some(index);
        }
    }
    mark_headings(&mut out.sections);
    if rebuild {
        report.tables = ctx.tables;
        report.images = ctx.images;
        report.paragraphs += ctx.paragraphs;
    }
    progress("Writing Word document");
    let bytes = docx::write(out, &ctx)?;
    Ok((bytes, report))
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
