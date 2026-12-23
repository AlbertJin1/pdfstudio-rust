//! Reads what is on a PDF page: characters, ruled lines, filled boxes, pictures, drawings and links.
//!
//! All coordinates are display points with the origin at the top left of the page.

use std::io::Cursor;

use anyhow::Result;
use image::DynamicImage;
use pdfium_render::prelude::*;

use crate::pdf::geometry::PageFrame;

/// Left, top, right, bottom.
pub type Area = [f32; 4];

pub fn overlap(a: f32, b: f32, c: f32, d: f32) -> f32 {
    (b.min(d) - a.max(c)).max(0.0)
}

pub fn inside(outer: &Area, x: f32, y: f32) -> bool {
    x >= outer[0] && x <= outer[2] && y >= outer[1] && y <= outer[3]
}

pub fn union(a: &Area, b: &Area) -> Area {
    [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]
}

/// How a character looks.
#[derive(Clone, Debug, PartialEq)]
pub struct Look {
    pub font: String,
    pub size: f32,
    pub bold: bool,
    pub italic: bool,
    pub color: [u8; 3],
    pub underline: bool,
    pub strike: bool,
    /// Colour behind the letters.
    pub shade: Option<[u8; 3]>,
    /// 1 for superscript, -1 for subscript.
    pub raised: i8,
    /// Position in [`Page::links`] plus one, 0 for none.
    pub link: usize,
}

#[derive(Clone, Debug)]
pub struct Glyph {
    pub ch: char,
    pub x0: f32,
    pub x1: f32,
    pub base: f32,
    pub look: Look,
}

/// Characters next to each other on one baseline.
#[derive(Clone, Debug)]
pub struct Line {
    pub glyphs: Vec<Glyph>,
    pub x0: f32,
    pub x1: f32,
    pub base: f32,
    pub size: f32,
}

impl Line {
    pub fn new(mut glyphs: Vec<Glyph>) -> Option<Line> {
        close_up(&mut glyphs);
        while glyphs.last().is_some_and(|g| g.ch.is_whitespace()) {
            glyphs.pop();
        }
        let lead = glyphs.iter().take_while(|g| g.ch.is_whitespace()).count();
        glyphs.drain(..lead);
        let mut sizes: Vec<f32> = glyphs.iter().filter(|g| !g.ch.is_whitespace()).map(|g| g.look.size).collect();
        sizes.sort_by(f32::total_cmp);
        let size = *sizes.get(sizes.len() / 2)?;
        // The baseline most characters stand on; raised ones do not count.
        let mut bases: Vec<f32> = glyphs.iter().filter(|g| g.look.size > 0.8 * size).map(|g| g.base).collect();
        bases.sort_by(f32::total_cmp);
        let base = *bases.get(bases.len() / 2)?;
        let x0 = glyphs.iter().map(|g| g.x0).fold(f32::MAX, f32::min);
        let x1 = glyphs.iter().map(|g| g.x1).fold(f32::MIN, f32::max);
        Some(Line { glyphs, x0, x1, base, size })
    }

    pub fn text(&self) -> String {
        self.glyphs.iter().map(|g| g.ch).collect()
    }

    pub fn top(&self) -> f32 {
        self.base - 0.76 * self.size
    }

    pub fn bottom(&self) -> f32 {
        self.base + 0.22 * self.size
    }

    pub fn middle(&self) -> f32 {
        self.base - 0.27 * self.size
    }

    pub fn first_word(&self) -> f32 {
        let end = self.glyphs.iter().position(|g| g.ch.is_whitespace()).unwrap_or(self.glyphs.len());
        self.glyphs[..end].last().map(|g| g.x1 - self.x0).unwrap_or(0.0)
    }

    pub fn area(&self) -> Area {
        [self.x0, self.top(), self.x1, self.bottom()]
    }
}

/// Takes the spaces out of letter-spaced words: "T I T L E" is one word.
fn close_up(glyphs: &mut Vec<Glyph>) {
    let letters: Vec<usize> = (0..glyphs.len()).filter(|i| !glyphs[*i].ch.is_whitespace()).collect();
    let alone = letters.windows(2).filter(|w| w[1] - w[0] > 1).count();
    if letters.len() < 4 || alone * 10 < letters.len() * 7 {
        return;
    }
    let gap = |w: &[usize]| glyphs[w[1]].x0 - glyphs[w[0]].x1;
    let mut gaps: Vec<f32> = letters.windows(2).map(gap).collect();
    gaps.sort_by(f32::total_cmp);
    let usual = gaps[gaps.len() / 2];
    if usual <= 0.0 {
        return;
    }
    let joined: Vec<usize> = letters.windows(2).filter(|w| w[1] - w[0] > 1 && gap(w) < 1.7 * usual).flat_map(|w| w[0] + 1..w[1]).collect();
    let mut i = 0;
    glyphs.retain(|_| {
        i += 1;
        !joined.contains(&(i - 1))
    });
}

/// A straight horizontal or vertical line.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rule {
    pub horizontal: bool,
    pub at: f32,
    pub from: f32,
    pub to: f32,
    pub width: f32,
    pub color: [u8; 3],
}

impl Rule {
    pub fn area(&self) -> Area {
        let w = self.width / 2.0;
        if self.horizontal { [self.from, self.at - w, self.to, self.at + w] } else { [self.at - w, self.from, self.at + w, self.to] }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fill {
    pub area: Area,
    pub color: [u8; 3],
}

#[derive(Clone, Debug)]
pub struct Picture {
    pub area: Area,
    pub bytes: std::sync::Arc<Vec<u8>>,
    pub jpeg: bool,
    /// Drawn behind the text of the page.
    pub behind: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Target {
    Web(String),
    Page(usize),
}

pub struct Page {
    pub width: f32,
    pub height: f32,
    pub lines: Vec<Line>,
    /// Text that does not run from left to right: the line, laid flat, and its angle.
    pub turned: Vec<(Line, f32)>,
    pub rules: Vec<Rule>,
    /// In drawing order.
    pub fills: Vec<Fill>,
    pub pictures: Vec<Picture>,
    pub links: Vec<Target>,
    pub letters: usize,
}

type Matrix = [f32; 6];

fn times(a: &Matrix, b: &Matrix) -> Matrix {
    [a[0] * b[0] + a[1] * b[2], a[0] * b[1] + a[1] * b[3], a[2] * b[0] + a[3] * b[2], a[2] * b[1] + a[3] * b[3], a[4] * b[0] + a[5] * b[2] + b[4], a[4] * b[1] + a[5] * b[3] + b[5]]
}

fn matrix_of(object: &PdfPageObject) -> Matrix {
    object.matrix().map(|m| [m.a(), m.b(), m.c(), m.d(), m.e(), m.f()]).unwrap_or([1.0, 0.0, 0.0, 1.0, 0.0, 0.0])
}

fn on_white(color: PdfColor) -> [u8; 3] {
    let a = color.alpha() as f32 / 255.0;
    [color.red(), color.green(), color.blue()].map(|c| (c as f32 * a + 255.0 * (1.0 - a)).round() as u8)
}

struct Reader<'a, 'b> {
    doc: &'a PdfDocument<'b>,
    frame: PageFrame,
    rules: Vec<Rule>,
    fills: Vec<Fill>,
    pictures: Vec<Picture>,
    /// Places of drawings that are more than straight lines and boxes.
    art: Vec<Area>,
    /// Small filled circles and squares, which may be bullets.
    dots: Vec<Fill>,
}

impl Reader<'_, '_> {
    fn object(&mut self, object: &PdfPageObject, parent: &Matrix) {
        let matrix = times(&matrix_of(object), parent);
        match object {
            PdfPageObject::Image(image) => {
                let corners = [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)].map(|(x, y)| self.place(&matrix, x, y));
                let area = bounds(corners);
                let (w, h) = (area[2] - area[0], area[3] - area[1]);
                if w < 3.0 || h < 3.0 {
                    return;
                }
                let Ok(picture) = image.get_processed_image(self.doc).or_else(|_| image.get_raw_image()) else { return };
                if let Some((bytes, jpeg)) = encode(limit(picture, 2400)) {
                    self.pictures.push(Picture { area, bytes: bytes.into(), jpeg, behind: false });
                }
            }
            PdfPageObject::Path(path) => self.path(path, object, &matrix),
            PdfPageObject::XObjectForm(form) => {
                for child in form.iter() {
                    self.object(&child, &matrix);
                }
            }
            PdfPageObject::Shading(_) => {
                if let Ok(b) = object.bounds() {
                    let r = self.frame.rect_to_display(&b.to_rect());
                    self.art.push([r[0], r[1], r[0] + r[2], r[1] + r[3]]);
                }
            }
            _ => {}
        }
    }

    fn place(&self, m: &Matrix, x: f32, y: f32) -> (f32, f32) {
        self.frame.to_display(m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5])
    }

    fn path(&mut self, path: &PdfPagePathObject, object: &PdfPageObject, matrix: &Matrix) {
        let stroke = path.is_stroked().unwrap_or(false).then(|| {
            let scale = (matrix[0].hypot(matrix[1]) + matrix[2].hypot(matrix[3])) / 2.0;
            (object.stroke_width().map(|w| w.value).unwrap_or(1.0) * scale, object.stroke_color().map(on_white).unwrap_or([0, 0, 0]))
        });
        let fill = path.fill_mode().is_ok_and(|m| m != PdfPathFillMode::None).then(|| object.fill_color().map(on_white).unwrap_or([0, 0, 0]));
        let invisible = |c: Option<Result<PdfColor, PdfiumError>>| c.is_some_and(|c| c.is_ok_and(|c| c.alpha() == 0));
        let stroke = stroke.filter(|_| !invisible(Some(object.stroke_color())));
        let fill = fill.filter(|_| !invisible(Some(object.fill_color())));
        if stroke.is_none() && fill.is_none() {
            return;
        }
        // Subpaths, each with its corner points; control points of curves only count as "curved".
        let mut parts: Vec<(Vec<(f32, f32)>, bool)> = Vec::new();
        let mut controls = 0;
        for segment in path.segments().raw().iter() {
            let (x, y) = segment.point();
            let point = self.place(matrix, x.value, y.value);
            match segment.segment_type() {
                PdfPathSegmentType::MoveTo => {
                    parts.push((vec![point], false));
                    controls = 0;
                }
                PdfPathSegmentType::BezierTo => {
                    controls += 1;
                    if let Some(part) = parts.last_mut() {
                        part.1 = true;
                        if controls % 3 == 0 {
                            part.0.push(point);
                        }
                    }
                }
                _ => {
                    controls = 0;
                    if let Some(part) = parts.last_mut() {
                        part.0.push(point);
                    }
                }
            }
        }
        let page = self.frame.display_size();
        for (points, curved) in parts {
            if points.len() < 2 {
                continue;
            }
            let a = bounds(points.iter().copied());
            let (w, h) = (a[2] - a[0], a[3] - a[1]);
            // Outside the page.
            if a[2] < 0.0 || a[3] < 0.0 || a[0] > page.0 || a[1] > page.1 {
                continue;
            }
            let straight = |i: usize| {
                let (p, q) = (points[i], points[(i + 1) % points.len()]);
                (p.0 - q.0).abs() < 0.6 || (p.1 - q.1).abs() < 0.6
            };
            if !curved && w.min(h) < 0.6 {
                // A line, or several on top of each other.
                if let Some((width, color)) = stroke.or(fill.map(|c| (w.min(h).max(0.5), c))) {
                    self.rule(a, w >= h, width.max(0.25), color);
                }
                continue;
            }
            let (cx, cy, radius) = ((a[0] + a[2]) / 2.0, (a[1] + a[3]) / 2.0, (w + h) / 4.0);
            let round = curved && points.iter().all(|p| ((p.0 - cx).hypot(p.1 - cy) - radius).abs() < 0.12 * radius);
            if let Some(color) = fill.filter(|_| (w - h).abs() < 0.12 * w && (1.5..9.0).contains(&w) && (round || !curved && points.len() <= 5)) {
                self.dots.push(Fill { area: a, color });
                continue;
            }
            let corner = |p: &(f32, f32)| (p.0 - a[0]).min(a[2] - p.0) + (p.1 - a[1]).min(a[3] - p.1);
            let boxy = if curved { points.len() >= 5 && points.iter().all(|p| corner(p) <= 0.36 * w.min(h)) } else { points.len() <= 6 && (0..points.len()).all(straight) && points.len() >= 4 && points.iter().all(|p| corner(p) < 0.6) };
            if boxy {
                if let Some(color) = fill {
                    if w.min(h) <= 2.6 {
                        self.rule(a, w >= h, w.min(h), color);
                    } else {
                        self.fills.push(Fill { area: a, color });
                    }
                }
                if let Some((width, color)) = stroke {
                    self.rule([a[0], a[1], a[2], a[1]], true, width, color);
                    self.rule([a[0], a[3], a[2], a[3]], true, width, color);
                    self.rule([a[0], a[1], a[0], a[3]], false, width, color);
                    self.rule([a[2], a[1], a[2], a[3]], false, width, color);
                }
            } else if !curved && fill.is_none() && (0..points.len() - 1).all(straight) {
                // Open or stepped outlines made of straight pieces.
                for pair in points.windows(2) {
                    let b = bounds([pair[0], pair[1]]);
                    if let Some((width, color)) = stroke {
                        self.rule(b, b[2] - b[0] >= b[3] - b[1], width, color);
                    }
                }
            } else {
                self.art.push(a);
            }
        }
    }

    fn rule(&mut self, a: Area, horizontal: bool, width: f32, color: [u8; 3]) {
        // White lines on a white page only separate cells; they are not drawn.
        let (at, from, to) = if horizontal { ((a[1] + a[3]) / 2.0, a[0], a[2]) } else { ((a[0] + a[2]) / 2.0, a[1], a[3]) };
        if to - from > 2.0 {
            self.rules.push(Rule { horizontal, at, from, to, width, color });
        }
    }
}

fn bounds(points: impl IntoIterator<Item = (f32, f32)>) -> Area {
    points.into_iter().fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |a, p| [a[0].min(p.0), a[1].min(p.1), a[2].max(p.0), a[3].max(p.1)])
}

fn limit(img: DynamicImage, side: u32) -> DynamicImage {
    if img.width().max(img.height()) > side { img.thumbnail(side, side) } else { img }
}

/// PNG for drawings and transparent pictures, JPEG where that is much smaller.
pub fn encode(img: DynamicImage) -> Option<(Vec<u8>, bool)> {
    let clear = img.color().has_alpha() && img.to_rgba8().pixels().any(|p| p[3] < 250);
    let mut png = Vec::new();
    let flat = if clear { img } else { DynamicImage::ImageRgb8(img.to_rgb8()) };
    flat.write_to(&mut Cursor::new(&mut png), image::ImageFormat::Png).ok()?;
    if !clear && png.len() > 200_000 {
        let mut jpeg = Vec::new();
        if image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 93).encode_image(&flat).is_ok() && jpeg.len() * 2 < png.len() {
            return Some((jpeg, true));
        }
    }
    Some((png, false))
}

/// Name Word should use for a PDF font: an installed family where there is one.
pub fn font_family(pdf_name: &str, fixed: bool, serif: bool) -> String {
    let plain: String = pdf_name.rsplit('+').next().unwrap_or(pdf_name).to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect();
    for (starts, family) in [("arial", "Arial"), ("helvetica", "Arial"), ("liberationsans", "Arial"), ("timesnewroman", "Times New Roman"), ("times", "Times New Roman"), ("liberationserif", "Times New Roman"), ("nimbusrom", "Times New Roman"), ("nimbussans", "Arial"), ("couriernew", "Courier New"), ("courier", "Courier New"), ("liberationmono", "Courier New"), ("nimbusmon", "Courier New")] {
        let special = ["arialblack", "arialnarrow", "arialrounded", "arialunicode"].iter().any(|s| plain.starts_with(s));
        if plain.starts_with(starts) && !special {
            return family.into();
        }
    }
    if let Some(i) = crate::fonts::match_system(pdf_name) {
        return crate::fonts::system_fonts()[i as usize].name.clone();
    }
    let installed = |name: &str| crate::fonts::match_system(name).map(|i| crate::fonts::system_fonts()[i as usize].name.clone());
    let looks = |words: &[&str]| words.iter().any(|w| plain.contains(w));
    if fixed || looks(&["mono", "code", "consol", "typewriter"]) {
        installed("Consolas").unwrap_or_else(|| "Courier New".into())
    } else if looks(&["roman", "serif", "garamond", "minion", "palatino", "book", "caslon", "cmr", "cmb", "cmti"]) && !looks(&["sans"]) || serif && !looks(&["sans", "gothic", "grotesk"]) {
        "Times New Roman".into()
    } else if looks(&["opensans", "roboto", "noto", "lato", "inter", "segoe", "sourcesans", "ubuntu", "dejavu", "verdana"]) {
        installed("Segoe UI").unwrap_or_else(|| "Arial".into())
    } else {
        "Arial".into()
    }
}

fn read_text(page: &PdfPage, frame: &PageFrame) -> (Vec<Line>, Vec<(Line, f32)>, usize) {
    let mut lines: Vec<Line> = Vec::new();
    let mut turned: Vec<(Line, f32)> = Vec::new();
    let mut letters = 0;
    let Ok(text) = page.text() else { return (lines, turned, 0) };
    let mut families: std::collections::HashMap<String, (String, bool, bool)> = Default::default();
    let mut run: Vec<Glyph> = Vec::new();
    let mut run_angle = 0.0f32;
    let mut flush = |run: &mut Vec<Glyph>, angle: f32| {
        let glyphs = std::mem::take(run);
        if angle == 0.0 {
            lines.extend(Line::new(glyphs));
        } else {
            turned.extend(Line::new(glyphs).map(|l| (l, angle)));
        }
    };
    let mut last_end = (0.0f32, 0.0f32);
    // Room of the last shape, and how many characters it stands for.
    let mut shape: Option<(f32, f32)> = None;
    let mut shared = 1;
    for ch in text.chars().iter() {
        let Some(c) = ch.unicode_char() else { continue };
        if c == '\r' || c == '\n' {
            flush(&mut run, run_angle);
            continue;
        }
        // PDFium marks a hyphen that splits a word at the end of a line this way.
        let c = if c == '\u{2}' { '\u{ad}' } else { c };
        if c.is_control() && c != '\t' || c == '\u{FFFE}' || c == '\u{FEFF}' {
            continue;
        }
        let generated = ch.is_generated().unwrap_or(false);
        if generated && c != ' ' {
            continue;
        }
        if generated {
            // Spaces PDFium put in have no reliable place: they fill the gap to the next character.
            if let Some(last) = run.last().filter(|g| g.ch != ' ').cloned() {
                run.push(Glyph { ch: ' ', x0: last.x1, x1: last.x1, ..last });
            }
            continue;
        }
        let Ok(rect) = ch.loose_bounds() else { continue };
        let box_ = frame.rect_to_display(&rect);
        let Ok((ox, oy)) = ch.origin() else { continue };
        let origin = frame.to_display(ox.value, oy.value);
        let size = ch.scaled_font_size().value.abs().max(0.5);
        let name = ch.font_name();
        let (family, named_bold, named_italic) = families
            .entry(name.clone())
            .or_insert_with(|| {
                let lower = name.to_lowercase();
                (font_family(&name, ch.font_is_fixed_pitch(), ch.font_is_serif()), ["bold", "black", "heavy", "demi"].iter().any(|w| lower.contains(w)), lower.contains("italic") || lower.contains("oblique"))
            })
            .clone();
        let heavy = matches!(ch.font_weight(), Some(PdfFontWeight::Weight600 | PdfFontWeight::Weight700Bold | PdfFontWeight::Weight800 | PdfFontWeight::Weight900));
        let angle = (ch.angle_degrees().unwrap_or(0.0) - frame.rotation as f32).rem_euclid(360.0);
        let angle = if angle < 2.0 || angle > 358.0 { 0.0 } else { angle };
        if !c.is_whitespace() {
            letters += 1;
        }
        let look = Look {
            font: family,
            size: (size * 2.0).round() / 2.0,
            bold: named_bold || heavy,
            italic: named_italic || ch.font_is_italic(),
            color: ch.fill_color().map(on_white).unwrap_or([0, 0, 0]),
            underline: false,
            strike: false,
            shade: None,
            raised: 0,
            link: 0,
        };
        let glyph = if angle == 0.0 {
            Glyph { ch: c, x0: origin.0.min(box_[0] + box_[2]), x1: (box_[0] + box_[2]).max(origin.0), base: origin.1, look }
        } else {
            // Laid flat: positions along the direction the text runs in, from the place it starts.
            let along = box_[2].max(box_[3]).min(size * 1.2);
            let from = run.first().filter(|_| run_angle == angle).map(|g| (g.x0, g.base)).unwrap_or(origin);
            let at = (origin.0 - from.0).hypot(origin.1 - from.1);
            Glyph { ch: c, x0: from.0 + at, x1: from.0 + at + along * 0.6, base: from.1, look }
        };
        // Joined letters (fi, tt) are one shape: its characters share the room.
        if angle == 0.0
            && run_angle == 0.0
            && !c.is_whitespace()
            && let Some(last) = run.last()
            && !last.ch.is_whitespace()
            && let Some((from, to)) = shape
            && (glyph.x0 - from).abs() < 0.02 * size
            && (glyph.base - last.base).abs() < 0.02 * size
        {
            shared += 1;
            let to = to.max(glyph.x1);
            shape = Some((from, to));
            run.push(glyph);
            let first = run.len().saturating_sub(shared);
            let step = (to - from) / shared as f32;
            for (i, g) in run[first..].iter_mut().enumerate() {
                (g.x0, g.x1) = (from + step * i as f32, from + step * (i + 1) as f32);
            }
            continue;
        }
        (shape, shared) = ((!c.is_whitespace()).then_some((glyph.x0, glyph.x1)), 1);
        if let Some(last) = run.last() {
            let reach = size.max(last.look.size);
            let apart = angle == 0.0 && ((glyph.base - last.base).abs() > 0.5 * reach || glyph.x0 < last_end.0 - 0.8 * reach || glyph.x0 - last_end.0 > 1.3 * reach && !c.is_whitespace());
            if angle != run_angle || apart {
                flush(&mut run, run_angle);
            }
        }
        run_angle = angle;
        if angle == 0.0 && !c.is_whitespace() {
            if let Some(last) = run.last()
                && !last.ch.is_whitespace()
                && glyph.x0 - last.x1 > 0.2 * size
            {
                let gap = Glyph { ch: ' ', x0: last.x1, x1: glyph.x0, ..last.clone() };
                run.push(gap);
            }
            last_end = (glyph.x1, glyph.base);
        }
        // Tabs are only wide spaces here.
        if c.is_whitespace() {
            if run.last().is_some_and(|g| g.ch != ' ') || !run.is_empty() && glyph.x1 > glyph.x0 && run.iter().rev().take_while(|g| g.ch == ' ').count() < 4 {
                run.push(Glyph { ch: if c == '\u{a0}' { c } else { ' ' }, ..glyph });
            }
        } else {
            run.push(glyph);
        }
    }
    flush(&mut run, run_angle);
    (lines, turned, letters)
}

/// Joins pieces of one line that the file holds separately, and marks raised and lowered characters.
fn join_lines(mut lines: Vec<Line>, rules: &[Rule]) -> Vec<Line> {
    lines.sort_by(|a, b| a.x0.total_cmp(&b.x0));
    let mut out: Vec<Line> = Vec::new();
    for line in lines {
        let fits = |l: &Line| {
            let (small, big) = if l.size < line.size { (l, &line) } else { (&line, l) };
            let gap = line.x0 - l.x1;
            let level = (l.base - line.base).abs();
            let same = level < 0.12 * big.size;
            // Footnote marks and exponents sit close to the text they belong to.
            let script = small.size < 0.8 * big.size && level < 0.55 * big.size && gap.abs() < 0.3 * big.size && small.glyphs.len() < 8;
            let crossed = || rules.iter().any(|r| !r.horizontal && r.at > l.x1 - 1.0 && r.at < line.x0 + 1.0 && r.from < line.base && r.to > line.top());
            gap > -0.6 * big.size && (same && gap < 0.95 * big.size || script) && !crossed()
        };
        match out.iter_mut().rev().find(|l| fits(l)) {
            Some(before) => {
                let gap = line.x0 - before.x1;
                if gap > 0.18 * line.size.min(before.size)
                    && let Some(last) = before.glyphs.last().cloned()
                {
                    before.glyphs.push(Glyph { ch: ' ', x0: last.x1, x1: line.x0, ..last });
                }
                before.glyphs.extend(line.glyphs);
                if let Some(joined) = Line::new(std::mem::take(&mut before.glyphs)) {
                    *before = joined;
                }
            }
            None => out.push(line),
        }
    }
    for line in &mut out {
        wide_spaces(line);
        let (size, base) = (line.size, line.base);
        for g in &mut line.glyphs {
            if g.look.size < 0.8 * size {
                let up = (base - g.base) / size;
                if up > 0.15 {
                    g.look.raised = 1;
                } else if up < -0.07 {
                    g.look.raised = -1;
                }
                if g.look.raised != 0 {
                    // Word makes raised characters smaller by itself.
                    g.look.size = size;
                }
            }
        }
    }
    out.sort_by(|a, b| a.base.total_cmp(&b.base).then(a.x0.total_cmp(&b.x0)));
    out
}

/// Puts back spaces in a row, which PDFium reports as one.
fn wide_spaces(line: &mut Line) {
    let glyphs = &line.glyphs;
    let wide: Vec<(usize, f32)> = (1..glyphs.len().saturating_sub(1)).filter(|i| glyphs[*i].ch == ' ' && glyphs[*i].x1 - glyphs[*i].x0 > 0.5).map(|i| (i, (glyphs[i + 1].x0 - glyphs[i - 1].x1) / (glyphs[i].x1 - glyphs[i].x0))).collect();
    let mut usual: Vec<f32> = wide.iter().map(|w| w.1).collect();
    usual.sort_by(f32::total_cmp);
    if usual.is_empty() || !(0.8..1.2).contains(&usual[usual.len() / 3]) {
        return;
    }
    for (i, ratio) in wide.into_iter().rev().filter(|w| (1.8..4.5).contains(&w.1)) {
        for _ in 1..ratio.round() as usize {
            let space = line.glyphs[i].clone();
            line.glyphs.insert(i, space);
        }
    }
}

/// Turns lines right under or through text into underlining and striking out.
fn mark_lines(lines: &mut [Line], rules: &mut Vec<Rule>) {
    rules.retain(|r| {
        if !r.horizontal || r.width > 2.6 {
            return true;
        }
        let mut used = false;
        for line in lines.iter_mut() {
            let down = (r.at - line.base) / line.size;
            let (under, through) = ((0.02..0.24).contains(&down), (-0.42..-0.16).contains(&down));
            // Longer than the text: a rule of the page or of a table.
            if !(under || through) || r.from < line.x0 - 3.0 || r.to > line.x1 + 3.0 {
                continue;
            }
            for g in line.glyphs.iter_mut().filter(|g| (g.x0 + g.x1) / 2.0 > r.from && (g.x0 + g.x1) / 2.0 < r.to) {
                g.look.underline |= under;
                g.look.strike |= through;
                used = true;
            }
        }
        !used
    });
    // Not under the space behind the last word.
    for line in lines {
        for i in 0..line.glyphs.len().saturating_sub(1) {
            if line.glyphs[i].ch == ' ' {
                let (under, through) = (line.glyphs[i + 1].look.underline, line.glyphs[i + 1].look.strike);
                line.glyphs[i].look.underline &= under;
                line.glyphs[i].look.strike &= through;
            }
        }
    }
}

/// Puts touching drawings together.
fn cluster(mut areas: Vec<Area>, reach: f32) -> Vec<Area> {
    loop {
        let mut merged = false;
        let mut out: Vec<Area> = Vec::new();
        for a in areas {
            match out.iter_mut().find(|b| a[0] < b[2] + reach && a[2] > b[0] - reach && a[1] < b[3] + reach && a[3] > b[1] - reach) {
                Some(b) => {
                    *b = union(b, &a);
                    merged = true;
                }
                None => out.push(a),
            }
        }
        areas = out;
        if !merged {
            return areas;
        }
    }
}

pub fn read(doc: &PdfDocument, page: &PdfPage, plain: impl Fn() -> Result<image::RgbaImage>) -> Page {
    let frame = PageFrame::of(page);
    let (width, height) = frame.display_size();
    let mut reader = Reader { doc, frame, rules: Vec::new(), fills: Vec::new(), pictures: Vec::new(), art: Vec::new(), dots: Vec::new() };
    for object in page.objects().iter() {
        reader.object(&object, &[1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);
    }
    let Reader { frame, mut rules, mut fills, mut pictures, mut art, dots, .. } = reader;
    let (lines, turned, letters) = read_text(page, &frame);
    let mut lines = join_lines(lines, &rules);
    mark_lines(&mut lines, &mut rules);

    // A box right behind some words is a highlight.
    fills.retain(|f| {
        let [x0, y0, x1, y1] = f.area;
        let mut inside = lines.iter_mut().filter(|l| l.middle() > y0 && l.middle() < y1 && l.x1 > x0 && l.x0 < x1);
        let (Some(line), None) = (inside.next(), inside.next()) else { return true };
        if y1 - y0 > 1.7 * line.size || y1 - y0 < 0.7 * line.size || x0 < line.x0 - 1.5 || x1 > line.x1 + 0.4 * line.size {
            return true;
        }
        for g in line.glyphs.iter_mut().filter(|g| (g.x0 + g.x1) / 2.0 > x0 && (g.x0 + g.x1) / 2.0 < x1) {
            g.look.shade = Some(f.color).filter(|c| *c != [255; 3]);
        }
        false
    });

    // Drawn bullets become characters.
    for dot in dots {
        let middle = (dot.area[1] + dot.area[3]) / 2.0;
        let line = lines.iter_mut().filter(|l| l.x0 > dot.area[2] && l.x0 - dot.area[2] < 3.0 * l.size && (l.middle() - middle).abs() < 0.35 * l.size).min_by(|a, b| a.x0.total_cmp(&b.x0));
        match line {
            Some(line) => {
                let look = Look { color: dot.color, bold: false, italic: false, underline: false, strike: false, raised: 0, size: line.size, ..line.glyphs[0].look.clone() };
                let space = Glyph { ch: ' ', x0: dot.area[2], x1: line.x0, base: line.base, look: look.clone() };
                line.glyphs.splice(0..0, [Glyph { ch: '•', x0: dot.area[0], x1: dot.area[2], base: line.base, look }, space]);
                line.x0 = dot.area[0];
            }
            None => art.push(dot.area),
        }
    }

    // Links.
    let mut links = Vec::new();
    for link in page.links().iter() {
        let Ok(rect) = link.rect() else { continue };
        let target = match link.action() {
            Some(PdfAction::Uri(uri)) => uri.uri().ok().filter(|u| !u.is_empty()).map(Target::Web),
            Some(PdfAction::LocalDestination(d)) => d.destination().ok().and_then(|d| d.page_index().ok()).map(|i| Target::Page(i as usize)),
            _ => link.destination().and_then(|d| d.page_index().ok()).map(|i| Target::Page(i as usize)),
        };
        let Some(target) = target else { continue };
        let r = frame.rect_to_display(&rect);
        links.push(target);
        for line in &mut lines {
            for g in &mut line.glyphs {
                if (g.x0 + g.x1) / 2.0 > r[0] && (g.x0 + g.x1) / 2.0 < r[0] + r[2] && g.base - 0.25 * g.look.size > r[1] && g.base - 0.25 * g.look.size < r[1] + r[3] {
                    g.look.link = links.len();
                }
            }
        }
    }

    // Drawings become pictures of their part of the page.
    let clip = |a: &Area| [a[0].max(0.0), a[1].max(0.0), a[2].min(width), a[3].min(height)];
    let mut full = None;
    let mut empty = None;
    for area in cluster(art, 5.0) {
        // Plain lines and boxes that touch the drawing belong to it.
        let mut area = area;
        loop {
            let before = area;
            let near = [area[0] - 3.0, area[1] - 3.0, area[2] + 3.0, area[3] + 3.0];
            let touches = |a: &Area| a[0] < near[2] && a[2] > near[0] && a[1] < near[3] && a[3] > near[1] && (a[2] - a[0]) < 0.9 * width;
            for a in rules.iter().map(|r| r.area()).chain(fills.iter().map(|f| f.area)) {
                if touches(&a) && area[2] - area[0] > 40.0 {
                    area = union(&area, &a);
                }
            }
            if area == before {
                break;
            }
        }
        let area = clip(&area);
        if area[2] - area[0] < 2.0 || area[3] - area[1] < 2.0 {
            continue;
        }
        let covered: Vec<&Line> = lines.iter().filter(|l| inside(&area, (l.x0 + l.x1) / 2.0, l.middle())).collect();
        let long = covered.iter().filter(|l| l.x1 - l.x0 > 0.55 * (area[2] - area[0]) && l.glyphs.len() > 25).count();
        let behind = long >= 2 || (area[2] - area[0]) * (area[3] - area[1]) > 0.55 * width * height && covered.len() > 4;
        const SCALE: f32 = 200.0 / 72.0;
        let whole = if behind { empty.get_or_insert_with(|| plain().ok()) } else { full.get_or_insert_with(|| crate::pdf::render::render_page_scaled(page, SCALE, 0).ok()) };
        let Some(whole) = whole else { continue };
        let k = whole.width() as f32 / width;
        let margin = 1.0;
        let grown = clip(&[area[0] - margin, area[1] - margin, area[2] + margin, area[3] + margin]);
        let cut = image::imageops::crop_imm(whole, (grown[0] * k) as u32, (grown[1] * k) as u32, ((grown[2] - grown[0]) * k).max(1.0) as u32, ((grown[3] - grown[1]) * k).max(1.0) as u32).to_image();
        if let Some((bytes, jpeg)) = encode(DynamicImage::ImageRgba8(cut)) {
            pictures.push(Picture { area: grown, bytes: bytes.into(), jpeg, behind });
        }
        if !behind {
            lines.retain(|l| !inside(&area, (l.x0 + l.x1) / 2.0, l.middle()));
            pictures.retain(|p| !(p.area != grown && inside(&area, p.area[0] + 1.0, p.area[1] + 1.0) && inside(&area, p.area[2] - 1.0, p.area[3] - 1.0)));
        }
        let within = |a: &Area| a[0] >= grown[0] - 1.0 && a[1] >= grown[1] - 1.0 && a[2] <= grown[2] + 1.0 && a[3] <= grown[3] + 1.0;
        rules.retain(|r| !within(&r.area()));
        fills.retain(|f| !within(&f.area));
    }
    pictures.iter_mut().for_each(|p| p.area = if p.behind { p.area } else { clip(&p.area) });
    pictures.retain(|p| p.area[2] - p.area[0] > 2.0 && p.area[3] - p.area[1] > 2.0);
    Page { width, height, lines, turned, rules, fills, pictures, links, letters }
}
