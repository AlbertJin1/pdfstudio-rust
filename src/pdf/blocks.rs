//! Reads a page into things a person would edit: paragraphs (rebuilt from the loose text fragments a PDF
//! stores), images and shapes. Also lays text out again when a paragraph is changed.
//!
//! Coordinates are display points (origin top-left, y down). Inside a paragraph they are *local*: x runs along
//! the first baseline from the paragraph's left edge and y runs down from it, so rotated text needs no special
//! treatment.

use std::collections::HashMap;

use pdfium_render::prelude::*;

use super::edit::FontChoice;
use super::geometry::PageFrame;

/// Marks a place where a line may break without a space (after the hyphen of a broken word).
pub const SOFT_BREAK: char = '\u{200B}';
const ASCENT: f32 = 0.92;
const DESCENT: f32 = 0.26;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Hash)]
pub enum TextAlign {
    #[default]
    Left,
    Center,
    Right,
    Justify,
}

/// Where the glyphs of a piece of text come from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FontSrc {
    /// A font already in the document: index into [`PageObjects::fonts`].
    Page(u16),
    Choice(FontChoice),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Style {
    pub font: FontSrc,
    pub size: f32,
    pub color: [u8; 3],
    pub alpha: u8,
    pub bold: bool,
    pub italic: bool,
    /// Horizontal scaling (1.0 = normal).
    pub stretch: f32,
}

/// Text with a style for every character.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Rich {
    pub text: String,
    /// Consecutive (length in characters, style); the lengths add up to the text.
    pub spans: Vec<(usize, Style)>,
}

impl Rich {
    pub fn len(&self) -> usize {
        self.spans.iter().map(|s| s.0).sum()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn push(&mut self, ch: char, style: Style) {
        self.text.push(ch);
        match self.spans.last_mut() {
            Some((n, last)) if *last == style => *n += 1,
            _ => self.spans.push((1, style)),
        }
    }

    pub fn from_chars(chars: impl IntoIterator<Item = (char, Style)>) -> Rich {
        let mut out = Rich::default();
        for (ch, style) in chars {
            out.push(ch, style);
        }
        out
    }

    pub fn chars(&self) -> Vec<(char, Style)> {
        let styles = self.spans.iter().flat_map(|(n, s)| std::iter::repeat_n(*s, *n));
        self.text.chars().zip(styles).collect()
    }

    pub fn style_at(&self, index: usize) -> Option<Style> {
        let mut at = 0;
        for (n, style) in &self.spans {
            at += n;
            if index < at {
                return Some(*style);
            }
        }
        self.spans.last().map(|s| s.1)
    }

    /// Takes over an edited string. What was typed gets the style of the text it was typed after (or `typing`).
    pub fn retype(&mut self, text: &str, typing: Option<Style>) {
        let old = self.chars();
        let new: Vec<char> = text.chars().collect();
        let prefix = old.iter().zip(&new).take_while(|(a, b)| a.0 == **b).count();
        let suffix = old[prefix..].iter().rev().zip(new[prefix..].iter().rev()).take_while(|(a, b)| a.0 == **b).count();
        let fallback = typing.or_else(|| prefix.checked_sub(1).and_then(|i| old.get(i)).or(old.first()).map(|c| c.1)).or(self.spans.first().map(|s| s.1));
        let Some(fallback) = fallback else { return };
        let middle = new[prefix..new.len() - suffix].iter().map(|c| (*c, fallback));
        let mut out = Rich::from_chars(old[..prefix].iter().copied().chain(middle).chain(old[old.len() - suffix..].iter().copied()));
        if out.spans.is_empty() {
            // Keep the style of an emptied paragraph for the next character.
            out.spans.push((0, fallback));
        }
        *self = out;
    }

    pub fn restyle(&mut self, range: std::ops::Range<usize>, mut change: impl FnMut(&mut Style)) {
        let mut chars = self.chars();
        for c in chars.iter_mut().skip(range.start).take(range.len()) {
            change(&mut c.1);
        }
        *self = Rich::from_chars(chars);
    }

    /// The text as someone would copy it.
    pub fn plain(&self) -> String {
        self.text.replace(SOFT_BREAK, "")
    }
}

/// A font used on the page.
#[derive(Clone, Debug, PartialEq)]
pub struct PageFont {
    /// Name inside the PDF, with its subset prefix.
    pub id: String,
    pub name: String,
    /// Closest font this program can write with.
    pub choice: FontChoice,
    pub bold: bool,
    pub italic: bool,
    pub embedded: bool,
    /// Width of each character seen on the page, for size 1.
    pub widths: HashMap<char, f32>,
    /// Characters the font can write: which of the fonts of this name has it, and its width for size 1.
    pub letters: HashMap<char, (u8, f32)>,
    /// `letters` has been filled in (see [`super::ownfont::learn`]).
    pub learned: bool,
    /// The letters as a font file for the screen.
    pub face: Option<std::sync::Arc<[u8]>>,
}

/// The font that writes one character.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pen {
    /// Font of the page, and which of the fonts of that name.
    Own(u16, u8),
    Choice(FontChoice, bool, bool),
}

#[derive(Clone, Debug, PartialEq)]
pub struct BlockLine {
    /// Character range in the paragraph's text.
    pub start: usize,
    pub end: usize,
    pub x: f32,
    pub base: f32,
    pub width: f32,
    /// Page objects that draw the line.
    pub objects: Vec<usize>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TextBlock {
    pub rich: Rich,
    pub lines: Vec<BlockLine>,
    /// Display point of the left end of the first baseline.
    pub origin: [f32; 2],
    /// Counter-clockwise angle of the text on screen, in degrees.
    pub angle: f32,
    pub align: TextAlign,
    /// Distance between baselines, in font sizes.
    pub leading: f32,
    /// Width the text wraps at; `None` for a single line, which simply grows.
    pub width: Option<f32>,
    pub indent: f32,
    /// Room each character takes on the page, with its kerning and spacing (empty for new text).
    pub advances: Vec<f32>,
}

impl TextBlock {
    pub fn change(&self) -> TextChange {
        TextChange { rich: self.rich.clone(), align: self.align, leading: self.leading, width: self.width }
    }

    pub fn natural_width(&self) -> f32 {
        self.lines.iter().map(|l| l.x + l.width).fold(1.0, f32::max)
    }

    /// Local point → display point.
    pub fn place(&self, x: f32, y: f32) -> [f32; 2] {
        let (s, c) = self.angle.to_radians().sin_cos();
        [self.origin[0] + c * x + s * y, self.origin[1] - s * x + c * y]
    }
}

/// The new state of a paragraph.
#[derive(Clone, Debug, PartialEq)]
pub struct TextChange {
    pub rich: Rich,
    pub align: TextAlign,
    pub leading: f32,
    pub width: Option<f32>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ExistingKind {
    Text(TextBlock),
    /// `upright` images are neither turned nor mirrored, so their pixels match what is on the page.
    Image { width: u32, height: u32, upright: bool },
    Shape,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ExistingObject {
    /// Lowest page-object index of the group; identifies it in edits.
    pub index: usize,
    pub objects: Vec<usize>,
    pub kind: ExistingKind,
    pub rect: [f32; 4],
}

impl ExistingObject {
    pub fn text(&self) -> Option<&TextBlock> {
        match &self.kind {
            ExistingKind::Text(block) => Some(block),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Word {
    pub rect: [f32; 4],
    pub line: u32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct PageObjects {
    pub objects: Vec<ExistingObject>,
    pub fonts: Vec<PageFont>,
    /// Every word in reading order, for marking up text.
    pub words: Vec<Word>,
    /// The page is a picture without any text (a scan).
    pub scanned: bool,
    /// Content is wrapped in a form, which cannot be edited piece by piece.
    pub grouped: bool,
}

impl PageObjects {
    pub fn get(&self, index: usize) -> Option<&ExistingObject> {
        self.objects.iter().find(|o| o.index == index)
    }

    /// Font, bold and italic to use when a style has to be drawn without the document's own font.
    pub fn substitute(&self, style: &Style) -> (FontChoice, bool, bool) {
        match style.font {
            FontSrc::Choice(choice) => (choice, style.bold, style.italic),
            FontSrc::Page(i) => (self.fonts.get(i as usize).map(|f| f.choice).unwrap_or_default(), style.bold, style.italic),
        }
    }

    pub fn font_label(&self, style: &Style) -> String {
        match style.font {
            FontSrc::Choice(choice) => choice.label().to_string(),
            FontSrc::Page(i) => self.fonts.get(i as usize).map(|f| f.name.clone()).unwrap_or_default(),
        }
    }

    /// The font that writes a character of this style: the document's own while it has the character.
    pub fn pen(&self, style: &Style, ch: char) -> Pen {
        if let FontSrc::Page(i) = style.font
            && let Some((variant, _)) = self.fonts.get(i as usize).and_then(|f| f.letters.get(&ch))
        {
            return Pen::Own(i, *variant);
        }
        let (choice, bold, italic) = self.substitute(style);
        Pen::Choice(super::edit::writer_for(ch, choice, bold, italic), bold, italic)
    }

    /// Width of a character in points.
    pub fn advance(&self, style: &Style, ch: char) -> f32 {
        if ch == SOFT_BREAK || ch == '\n' {
            return 0.0;
        }
        if let FontSrc::Page(i) = style.font
            && let Some(font) = self.fonts.get(i as usize)
        {
            let width = if font.learned { font.letters.get(&ch).map(|l| &l.1) } else { font.widths.get(&ch) };
            if let Some(width) = width {
                return width * style.size * style.stretch;
            }
        }
        let (choice, bold, italic) = self.substitute(style);
        super::edit::char_width(ch, choice, bold, italic, style.size) * style.stretch
    }
}

fn clean_font(name: &str) -> String {
    let name = name.rsplit('+').next().unwrap_or(name);
    name.split(',').next().unwrap_or(name).to_string()
}

fn describe_font(id: &str, font: &PdfFont) -> PageFont {
    let lower = id.to_lowercase();
    let heavy = font.weight().map(|w| matches!(w, PdfFontWeight::Weight600 | PdfFontWeight::Weight700Bold | PdfFontWeight::Weight800 | PdfFontWeight::Weight900)).unwrap_or(false);
    let bold = ["bold", "black", "heavy"].iter().any(|w| lower.contains(w)) || heavy;
    let italic = lower.contains("italic") || lower.contains("oblique") || font.is_italic();
    let mono = font.is_fixed_pitch() || lower.contains("courier") || lower.contains("mono");
    let serif = font.is_serif() || ["times", "georgia", "cambria", "garamond", "minion", "palatino", "roman"].iter().any(|w| lower.contains(w)) || lower.contains("serif") && !lower.contains("sans");
    let choice = match crate::fonts::match_system(id) {
        Some(i) => FontChoice::System(i),
        None if mono => FontChoice::Mono,
        None if serif => FontChoice::Serif,
        None => FontChoice::Sans,
    };
    PageFont { id: id.to_string(), name: clean_font(id), choice, bold, italic, embedded: font.is_embedded().unwrap_or(true), widths: HashMap::new(), letters: HashMap::new(), learned: false, face: None }
}

/// One text object, positioned on its baseline.
struct Run {
    index: usize,
    text: String,
    style: Style,
    /// Baseline start in display points.
    at: [f32; 2],
    width: f32,
    angle: f32,
    /// Where each character starts, when the page tells.
    xs: Option<Vec<f32>>,
}

struct Segment {
    chars: Vec<(char, Style)>,
    /// Where each character starts.
    xs: Vec<f32>,
    objects: Vec<usize>,
    x0: f32,
    x1: f32,
    base: f32,
    size: f32,
    /// Shares its row with other segments (a table row or columns).
    crowded: bool,
}

impl Segment {
    fn first_word(&self, page: &PageObjects) -> f32 {
        self.chars.iter().take_while(|c| !c.0.is_whitespace()).map(|(c, s)| page.advance(s, *c)).sum()
    }
    fn uniform(&self) -> Option<(FontSrc, bool, [u8; 3])> {
        let mut styles = self.chars.iter().filter(|c| !c.0.is_whitespace()).map(|c| (c.1.font, c.1.bold, c.1.color));
        let first = styles.next()?;
        styles.all(|s| s == first).then_some(first)
    }
}

/// Reads everything that can be edited on a page.
pub fn extract(page: &PdfPage) -> PageObjects {
    let frame = PageFrame::of(page);
    let (page_w, page_h) = frame.display_size();
    let page_area = (page_w * page_h).max(1.0);
    let mut out = PageObjects::default();
    let Ok(text_page) = page.text() else { return out };

    // Characters: widths per font, and words.
    let mut seen: HashMap<(String, char), Vec<f32>> = HashMap::new();
    let mut open: Option<(Word, f32)> = None;
    let mut line = 0;
    // Characters by baseline (whole points), in the order they are drawn: x, y and the character.
    let mut origins: HashMap<i32, Vec<(f32, f32, char)>> = HashMap::new();
    for ch in text_page.chars().iter() {
        let Some(c) = ch.unicode_char() else { continue };
        let Ok(bounds) = ch.loose_bounds() else { continue };
        let rect = frame.rect_to_display(&bounds);
        if c.is_whitespace() || c.is_control() || rect[2] <= 0.0 || rect[3] <= 0.0 {
            out.words.extend(open.take().map(|w| w.0));
            if c == '\n' || c == '\r' {
                line += 1;
            }
        } else {
            match &mut open {
                Some((word, end)) if (rect[0] - *end).abs() < rect[3] * 0.6 && (rect[1] - word.rect[1]).abs() < rect[3] * 0.5 => {
                    let right = rect[0] + rect[2];
                    let (top, bottom) = (word.rect[1].min(rect[1]), (word.rect[1] + word.rect[3]).max(rect[1] + rect[3]));
                    word.rect = [word.rect[0], top, right.max(word.rect[0] + word.rect[2]) - word.rect[0], bottom - top];
                    *end = right;
                }
                _ => {
                    out.words.extend(open.take().map(|w| w.0));
                    open = Some((Word { rect, line }, rect[0] + rect[2]));
                }
            }
        }
        if let Ok((x, y)) = ch.origin()
            && !ch.is_generated().unwrap_or(false)
        {
            let (x, y) = frame.to_display(x.value, y.value);
            origins.entry(y.round() as i32).or_default().push((x, y, if matches!(c, '\u{2}' | '\u{FFFE}') { '-' } else { c }));
        }
        let size = ch.scaled_font_size().value;
        if size > 0.1 && !ch.is_generated().unwrap_or(false) && !c.is_control() && ch.angle_degrees().map(|a| a.abs() < 0.5).unwrap_or(false) {
            let (w, h) = (bounds.width().value, bounds.height().value);
            if w > 0.0 && w < 4.0 * h.max(size) {
                seen.entry((ch.font_name(), c)).or_default().push(w / size);
            }
        }
    }
    out.words.extend(open.take().map(|w| w.0));

    let mut fonts: HashMap<String, u16> = HashMap::new();
    let mut runs: Vec<Run> = Vec::new();
    let mut picture = 0.0f32;
    let mut forms = false;
    let total = page.objects().len();
    for (index, object) in page.objects().iter().enumerate() {
        let Ok(bounds) = object.bounds() else { continue };
        let rect = frame.rect_to_display(&bounds.to_rect());
        match &object {
            PdfPageObject::Text(text) => {
                if text.render_mode() == PdfPageTextRenderMode::Invisible {
                    continue;
                }
                let content: String = text_page.for_object(text).chars().map(|c| if matches!(c, '\u{2}' | '\u{FFFE}') { '-' } else { c }).filter(|c| !c.is_control()).collect();
                if content.trim().is_empty() {
                    continue;
                }
                let Ok(m) = object.matrix() else { continue };
                let font = text.font();
                let id = font.name();
                let next = fonts.len() as u16;
                let key = *fonts.entry(id.clone()).or_insert(next);
                if key == next && out.fonts.len() == next as usize {
                    let mut described = describe_font(&id, &font);
                    for ((name, c), widths) in &mut seen {
                        if *name == id || clean_font(name) == described.name {
                            widths.sort_by(f32::total_cmp);
                            described.widths.insert(*c, widths[widths.len() / 2]);
                        }
                    }
                    out.fonts.push(described);
                }
                let (sx, sy) = (m.a().hypot(m.b()), m.c().hypot(m.d()));
                let size = text.unscaled_font_size().value.abs() * sy;
                if size < 0.5 {
                    continue;
                }
                let start = frame.to_display(m.e(), m.f());
                let ahead = frame.to_display(m.e() + m.a(), m.f() + m.b());
                let angle = (start.1 - ahead.1).atan2(ahead.0 - start.0).to_degrees();
                let color = object.fill_color().ok();
                let described = &out.fonts[key as usize];
                let style = Style {
                    font: FontSrc::Page(key),
                    size,
                    color: color.map(|c| [c.red(), c.green(), c.blue()]).unwrap_or([0, 0, 0]),
                    alpha: color.map(|c| c.alpha()).unwrap_or(255),
                    bold: described.bold,
                    italic: described.italic,
                    stretch: if sy > 0.0 { (sx / sy).clamp(0.2, 5.0) } else { 1.0 },
                };
                let angle = if angle.abs() < 0.6 { 0.0 } else { angle };
                let ink = if angle == 0.0 { rect[0] + rect[2] - start.0 } else { rect[2].hypot(rect[3]) };
                let advance: f32 = content.trim_end().chars().map(|c| out.advance(&style, c)).sum();
                // Kerning and spacing inside the object make the drawn width the better measure when they differ.
                let width = if angle != 0.0 { advance } else if (advance - ink).abs() < size * 0.35 { advance.max(ink) } else { ink.max(size * 0.1) };
                let xs = if angle == 0.0 { locate(&origins, &content, [start.0, start.1], width, size, |c| out.advance(&style, c)) } else { None };
                runs.push(Run { index, text: content, style, at: [start.0, start.1], width, angle, xs });
            }
            PdfPageObject::Image(image) => {
                if rect[2] <= 0.5 || rect[3] <= 0.5 {
                    continue;
                }
                picture = picture.max(rect[2] * rect[3] / page_area);
                let upright = object.matrix().is_ok_and(|m| {
                    let (o, x, y) = (frame.to_display(m.e(), m.f()), frame.to_display(m.e() + m.a(), m.f() + m.b()), frame.to_display(m.e() + m.c(), m.f() + m.d()));
                    x.0 > o.0 && y.1 < o.1 && (x.1 - o.1).abs() < 0.5 && (y.0 - o.0).abs() < 0.5
                });
                let kind = ExistingKind::Image { width: image.width().unwrap_or(0) as u32, height: image.height().unwrap_or(0) as u32, upright };
                out.objects.push(ExistingObject { index, objects: vec![index], kind, rect });
            }
            PdfPageObject::Path(path) => {
                // Page-sized panels would only get in the way, and maps hold thousands of paths.
                let visible = path.is_stroked().unwrap_or(false) || path.fill_mode().map(|m| m != PdfPathFillMode::None).unwrap_or(false);
                if visible && total < 4000 && rect[2] * rect[3] < page_area * 0.4 && rect[2] < page_w * 0.97 && rect[2] + rect[3] > 3.0 {
                    out.objects.push(ExistingObject { index, objects: vec![index], kind: ExistingKind::Shape, rect });
                }
            }
            PdfPageObject::XObjectForm(_) => forms |= rect[2] * rect[3] > page_area * 0.1,
            _ => {}
        }
    }
    let blocks = paragraphs(&out, runs, page_w);
    out.scanned = blocks.is_empty() && picture > 0.5;
    out.grouped = blocks.is_empty() && !out.scanned && forms;
    for block in blocks {
        let mut objects: Vec<usize> = block.lines.iter().flat_map(|l| l.objects.iter().copied()).collect();
        objects.sort_unstable();
        let rect = bounds(&out, &block, None);
        out.objects.push(ExistingObject { index: objects[0], objects, kind: ExistingKind::Text(block), rect });
    }
    out.objects.sort_by_key(|o| o.index);
    out
}

/// Finds the characters of a text object on the page and returns where each one starts.
fn locate(origins: &HashMap<i32, Vec<(f32, f32, char)>>, text: &str, at: [f32; 2], width: f32, size: f32, natural: impl Fn(char) -> f32) -> Option<Vec<f32>> {
    let row = at[1].round() as i32;
    let near = (row - 1..=row + 1).filter_map(|y| origins.get(&y)).flatten();
    let mut near: Vec<_> = near.filter(|o| (o.1 - at[1]).abs() < 0.12 * size + 0.05 && o.0 > at[0] - 0.05 * size && o.0 < at[0] + width + 0.05 * size).collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut xs: Vec<f32> = Vec::new();
    let mut from = 0;
    let mut end = at[0];
    for ch in text.chars() {
        match near[from..].iter().position(|o| o.2 == ch) {
            Some(i) if ch != ' ' || near[from + i].0 < end + size => {
                from += i + 1;
                xs.push(near[from - 1].0);
            }
            _ if ch == ' ' => xs.push(end),
            _ => return None,
        }
        end = xs[xs.len() - 1] + natural(ch);
    }
    // Joined letters (fi, tf) are one shape: its characters share a place, and get the room by their widths.
    let widths: Vec<f32> = text.chars().map(&natural).collect();
    let mut i = 0;
    while i < xs.len() {
        let same = xs[i..].iter().take_while(|x| (**x - xs[i]).abs() < 0.02 * size).count();
        let sum: f32 = widths[i..i + same].iter().sum();
        if same > 1 && sum > 0.0 {
            let room = xs.get(i + same).copied().unwrap_or(at[0] + width) - xs[i];
            // A joined shape is a little wider than its letters; what is left over goes evenly around them.
            let slack = room - sum;
            let (k, gap) = if slack.abs() < 0.2 * size { (1.0, slack / (same + 1) as f32) } else { (room / sum, 0.0) };
            let mut x = xs[i];
            for j in i..i + same {
                x += gap;
                xs[j] = x;
                x += widths[j] * k;
            }
        }
        i += same;
    }
    // Overlapping or doubled text is not what it seems.
    xs.windows(2).all(|w| w[1] >= w[0] - 0.3 * size && w[1] - w[0] < 6.0 * size).then_some(xs)
}

fn paragraphs(page: &PageObjects, runs: Vec<Run>, page_w: f32) -> Vec<TextBlock> {
    let (mut level, rotated): (Vec<Run>, Vec<Run>) = runs.into_iter().partition(|r| r.angle == 0.0);
    let mut blocks = Vec::new();
    for run in rotated {
        let text = run.text.trim_end();
        let rich = Rich::from_chars(text.chars().map(|c| (c, run.style)));
        let line = BlockLine { start: 0, end: rich.len(), x: 0.0, base: 0.0, width: run.width, objects: vec![run.index] };
        blocks.push(TextBlock { rich, lines: vec![line], origin: run.at, angle: run.angle, align: TextAlign::Left, leading: 1.2, width: None, indent: 0.0, advances: Vec::new() });
    }

    // Rows: fragments that share a baseline.
    level.sort_by(|a, b| a.at[1].total_cmp(&b.at[1]).then(a.at[0].total_cmp(&b.at[0])));
    let mut rows: Vec<Vec<Run>> = Vec::new();
    for run in level {
        match rows.last_mut() {
            Some(row) if (row[0].at[1] - run.at[1]).abs() < 0.22 * row[0].style.size.min(run.style.size) => row.push(run),
            _ => rows.push(vec![run]),
        }
    }
    // Segments: a wide gap ends one (columns, table cells).
    let mut segments: Vec<Segment> = Vec::new();
    for mut row in rows {
        row.sort_by(|a, b| a.at[0].total_cmp(&b.at[0]));
        let first = segments.len();
        for run in row {
            let size = run.style.size;
            let lead: f32 = run.text.chars().take_while(|c| c.is_whitespace()).map(|c| page.advance(&run.style, c)).sum();
            let (x0, x1) = (run.at[0] + lead, run.at[0] + run.width);
            let gap = segments.get(first..).and_then(|s| s.last()).map(|s| x0 - s.x1);
            let text = run.text.trim();
            let skipped = run.text.chars().take_while(|c| c.is_whitespace()).count();
            let xs: Vec<f32> = match &run.xs {
                Some(xs) => xs[skipped..skipped + text.chars().count()].to_vec(),
                None => {
                    // Spread evenly over the width the text has.
                    let natural: f32 = text.chars().map(|c| page.advance(&run.style, c)).sum();
                    let k = if natural > 0.0 { (x1 - x0) / natural } else { 1.0 };
                    text.chars().scan(x0, |x, c| Some(std::mem::replace(x, *x + page.advance(&run.style, c) * k))).collect()
                }
            };
            match gap {
                Some(gap) if gap < 1.2 * size && gap > -0.8 * size => {
                    let segment = segments.last_mut().expect("an open segment");
                    let spaced = gap > 0.17 * size;
                    if spaced {
                        let style = segment.chars.last().map(|c| c.1).unwrap_or(run.style);
                        segment.chars.push((' ', style));
                        segment.xs.push(segment.x1);
                    }
                    segment.xs.extend(xs);
                    segment.chars.extend(text.chars().map(|c| (c, run.style)));
                    segment.objects.push(run.index);
                    segment.x1 = segment.x1.max(x1);
                    segment.size = segment.size.max(size);
                }
                _ => segments.push(Segment { chars: text.chars().map(|c| (c, run.style)).collect(), xs, objects: vec![run.index], x0, x1, base: run.at[1], size, crowded: false }),
            }
        }
        if segments.len() - first > 1 {
            segments[first..].iter_mut().for_each(|s| s.crowded = true);
        }
    }

    // Paragraphs: segments stacked at a steady distance with a common edge or centre.
    let mut groups: Vec<Vec<Segment>> = Vec::new();
    for segment in segments {
        let fits = |group: &Vec<Segment>| {
            let last = group.last().expect("groups are never empty");
            let size = last.size.max(segment.size);
            let gap = segment.base - last.base;
            if gap < 0.75 * size || gap > 1.62 * size || (last.size - segment.size).abs() > 0.12 * size {
                return false;
            }
            let cell = |s: &Segment| s.crowded && s.x1 - s.x0 < 14.0 * s.size;
            if cell(last) && cell(&segment) {
                return false;
            }
            if let (Some(a), Some(b)) = (last.uniform(), segment.uniform())
                && a != b
                && group.iter().all(|s| s.uniform() == Some(a))
            {
                return false;
            }
            if group.len() > 1 && (gap - (last.base - group[group.len() - 2].base)).abs() > 0.14 * size {
                return false;
            }
            let near = |a: f32, b: f32| (a - b).abs() < 0.3 * size;
            let left = group.iter().skip(1).map(|s| s.x0).next().unwrap_or(last.x0);
            let centred = near((last.x0 + last.x1) / 2.0, (segment.x0 + segment.x1) / 2.0);
            let indented = group.len() == 1 && last.x0 > segment.x0 && last.x0 - segment.x0 < 3.6 * size && last.x1 - segment.x0 > 12.0 * size;
            near(left, segment.x0) || indented || centred || near(last.x1, segment.x1)
        };
        match groups.iter().rposition(fits) {
            Some(i) => groups[i].push(segment),
            None => groups.push(vec![segment]),
        }
    }
        // Right edge of the text on the page, and the usual text size.
    let column = groups.iter().flatten().map(|s| s.x1).fold(0.0, f32::max);
    let mut sizes: Vec<(f32, usize)> = groups.iter().flatten().map(|s| (s.size, s.chars.len())).collect();
    sizes.sort_by(|a, b| a.0.total_cmp(&b.0));
    let half = sizes.iter().map(|s| s.1).sum::<usize>() / 2;
    let body = sizes.iter().scan(0, |n, s| { *n += s.1; Some((*n, s.0)) }).find(|s| s.0 > half).map(|s| s.1).unwrap_or(12.0);
    blocks.extend(groups.into_iter().map(|g| build(page, g, page_w, column, body)));
    blocks
}

fn build(page: &PageObjects, group: Vec<Segment>, page_w: f32, column: f32, body: f32) -> TextBlock {
    let size = group[0].size;
    let left = group.iter().map(|s| s.x0).fold(f32::MAX, f32::min);
    let right = group.iter().map(|s| s.x1).fold(f32::MIN, f32::max);
    let spread = |values: &mut dyn Iterator<Item = f32>| {
        let (lo, hi) = values.fold((f32::MAX, f32::MIN), |(lo, hi), v| (lo.min(v), hi.max(v)));
        hi - lo
    };
    let tolerance = 0.3 * size;
    let n = group.len();
    let indent = if n > 1 { group[0].x0 - left } else { 0.0 };
    // The first line may start further in, but never further out, than the rest.
    let hanging = group.iter().skip(1).map(|s| s.x0).fold(f32::MAX, f32::min) - left;
    let lefts = n > 1 && spread(&mut group.iter().skip(1).map(|s| s.x0)) < tolerance && hanging < tolerance;
    let align = if n == 1 {
        // A lone line in the middle of the page is a centred heading.
        let (l, r) = (left, page_w - right);
        if (l - r).abs() < 0.3 * size && l > page_w * 0.2 { TextAlign::Center } else { TextAlign::Left }
    } else if lefts && (indent < 0.3 * size || group[0].x1 - left > 12.0 * size) && !(n == 2 && indent > tolerance && spread(&mut group.iter().map(|s| (s.x0 + s.x1) / 2.0)) < tolerance) {
        let flush = n > 2 && spread(&mut group[..n - 1].iter().map(|s| s.x1)) < 0.12 * size;
        if flush { TextAlign::Justify } else { TextAlign::Left }
    } else if spread(&mut group.iter().map(|s| (s.x0 + s.x1) / 2.0)) < tolerance {
        TextAlign::Center
    } else if spread(&mut group.iter().map(|s| s.x1)) < tolerance {
        TextAlign::Right
    } else {
        TextAlign::Left
    };
    let mut gaps: Vec<f32> = group.windows(2).map(|w| (w[1].base - w[0].base) / w[1].size.max(0.1)).collect();
    gaps.sort_by(f32::total_cmp);
    let leading = gaps.get(gaps.len() / 2).copied().unwrap_or(1.2);
    // A heading wraps at the edge of the page's text, not at its own longest line.
    let heading = align == TextAlign::Left && n > 1 && size > 1.25 * body && group.iter().all(|s| !s.crowded);
    let edge = if heading { right.max(column) } else { right };
    let top = group[0].base;
    let mut chars: Vec<(char, Style)> = Vec::new();
    let mut advances: Vec<f32> = Vec::new();
    let mut lines = Vec::new();
    for (i, segment) in group.iter().enumerate() {
        let start = chars.len();
        chars.extend(&segment.chars);
        advances.extend(segment.xs.windows(2).map(|w| w[1] - w[0]));
        advances.extend(segment.xs.last().map(|x| segment.x1 - x));
        lines.push(BlockLine { start, end: chars.len(), x: segment.x0 - left, base: segment.base - top, width: segment.x1 - segment.x0, objects: segment.objects.clone() });
        if let (Some(next), Some((last, style))) = (group.get(i + 1), segment.chars.last().copied()) {
            // The line wrapped if the next word had no room left; otherwise the break was made on purpose.
            let room = edge - segment.x1 - page.advance(&style, ' ');
            let wrapped = next.first_word(page) > room - 0.05 * size;
            let hyphen = last == '-' && segment.chars.len() > 1 && segment.chars[segment.chars.len() - 2].0.is_alphabetic();
            chars.push((if !wrapped || align == TextAlign::Right { '\n' } else if hyphen { SOFT_BREAK } else { ' ' }, style));
            advances.push(page.advance(&style, chars[chars.len() - 1].0));
        }
    }
    TextBlock { rich: Rich::from_chars(chars), lines, origin: [left, top], angle: 0.0, align, leading, width: (n > 1).then_some(edge - left), indent: if align == TextAlign::Left || align == TextAlign::Justify { indent } else { 0.0 }, advances }
}

/// Room each character of a changed paragraph takes. What was not changed keeps its exact spacing, so that
/// nothing moves that does not have to.
pub fn advances(page: &PageObjects, block: &TextBlock, change: &TextChange) -> Vec<f32> {
    let new = change.rich.chars();
    let mut out: Vec<f32> = new.iter().map(|(c, s)| page.advance(s, *c)).collect();
    let old = block.rich.chars();
    if block.advances.len() != old.len() {
        return out;
    }
    let (n, m) = (new.len(), old.len());
    let prefix = old.iter().zip(&new).take_while(|(a, b)| a == b).count();
    let suffix = old[prefix..].iter().rev().zip(new[prefix..].iter().rev()).take_while(|(a, b)| a == b).count();
    let kept = (0..prefix).map(|i| (i, i)).chain((0..suffix).map(|k| (m - 1 - k, n - 1 - k)));
    for (was, now) in kept {
        // Spaces of justified text are stretched line by line; the last letter of a line has no kerning.
        let justified = block.align == TextAlign::Justify && old[was].0 == ' ';
        let last = block.lines.iter().any(|l| l.end == was + 1);
        if !justified && !last && (block.advances[was] - out[now]).abs() < old[was].1.size {
            out[now] = block.advances[was];
        }
    }
    out
}

/// Room for each character of a laid-out line, adding up to the width of the line.
pub fn line_advances(block: &TextBlock, line: &LaidLine, advances: &[f32], chars: &[(char, Style)]) -> Vec<f32> {
    let mut out: Vec<f32> = (line.start..line.end).map(|i| advances[i] + if chars[i].0 == ' ' { line.stretch } else { 0.0 }).collect();
    if let Some(k) = line.keep {
        let was = &block.lines[k];
        if block.advances.len() == block.rich.len() && was.end - was.start == out.len() {
            return block.advances[was.start..was.end].to_vec();
        }
        // Spread by the original document.
        let spaces = chars[line.start..line.end].iter().filter(|c| c.0 == ' ').count();
        let slack = line.width - out.iter().sum::<f32>();
        for (advance, c) in out.iter_mut().zip(&chars[line.start..line.end]) {
            if spaces == 0 {
                *advance += slack / (line.end - line.start).max(1) as f32;
            } else if c.0 == ' ' {
                *advance += slack / spaces as f32;
            }
        }
    }
    out
}

#[derive(Clone, Debug, PartialEq)]
pub struct LaidLine {
    pub start: usize,
    pub end: usize,
    pub x: f32,
    pub base: f32,
    pub width: f32,
    pub size: f32,
    /// Extra room added to every space (justified text).
    pub stretch: f32,
    /// The line is unchanged: index of the original line whose objects can stay.
    pub keep: Option<usize>,
}

/// Breaks a changed paragraph into lines. Lines before and after the change keep their original breaks.
pub fn layout(page: &PageObjects, block: &TextBlock, change: &TextChange) -> Vec<LaidLine> {
    let old = block.rich.chars();
    let new = change.rich.chars();
    let (n, m) = (new.len(), old.len());
    let prefix = old.iter().zip(&new).take_while(|(a, b)| a == b).count();
    let suffix = old[prefix..].iter().rev().zip(new[prefix..].iter().rev()).take_while(|(a, b)| a == b).count();
    let steady = change.width == block.width && change.align == block.align;
    let limit = change.width.unwrap_or(f32::INFINITY);
    let advances = advances(page, block, change);
    let original = |start: usize| -> Option<(usize, usize)> {
        if !steady {
            return None;
        }
        let word_end = |from: usize| from + old[from.min(m)..].iter().take_while(|c| !c.0.is_whitespace()).count();
        if let Some(k) = block.lines.iter().position(|l| l.start == start) {
            let line = &block.lines[k];
            let settled = match block.lines.get(k + 1) {
                Some(next) => word_end(next.start) < prefix || prefix == m && n == m,
                None => prefix == m && n == m,
            };
            if settled || line.end < prefix && old.get(line.end).is_some_and(|c| c.0 == '\n') {
                return Some((k, line.end));
            }
        }
        if start + suffix >= n && start + m >= n {
            let k = block.lines.iter().position(|l| l.start == start + m - n)?;
            return Some((k, block.lines[k].end + n - m));
        }
        None
    };
    let mut lines: Vec<LaidLine> = Vec::new();
    let mut p = 0;
    loop {
        let paragraph_end = new[p..].iter().position(|c| c.0 == '\n').map(|i| p + i).unwrap_or(n);
        let indent = if p == 0 { block.indent } else { 0.0 };
        let found = original(p);
        let (end, keep) = match found {
            Some((k, end)) => (end, Some(k)),
            None => {
                let (mut x, mut end, mut chance) = (0.0, paragraph_end, None);
                for (i, (c, style)) in new[p..paragraph_end].iter().enumerate() {
                    if *c == ' ' || *c == SOFT_BREAK {
                        chance = Some(p + i);
                    }
                    x += advances[p + i];
                    if x > limit - indent + 0.02 * style.size + 0.2 && *c != ' '
                        && let Some(at) = chance.filter(|at| *at > p)
                    {
                        end = at;
                        break;
                    }
                }
                (end, None)
            }
        };
        let width = match keep {
            Some(k) => block.lines[k].width,
            None => {
                let visible = new[p..end].iter().rposition(|c| c.0 != ' ').map(|i| p + i + 1).unwrap_or(p);
                advances[p..visible].iter().sum()
            }
        };
        let size = new[p..end].iter().map(|c| c.1.size).fold(0.0, f32::max);
        let size = if size > 0.0 { size } else { change.rich.style_at(p).map(|s| s.size).unwrap_or(12.0) };
        lines.push(LaidLine { start: p, end, x: indent, base: 0.0, width, size, stretch: 0.0, keep });
        if end >= n {
            break;
        }
        p = end + 1;
    }

    let room = change.width.unwrap_or_else(|| block.natural_width());
    for i in 0..lines.len() {
        let base = if i == 0 {
            // Keep the top edge where it was when the size changes.
            (lines[0].size - block.rich.style_at(0).map(|s| s.size).unwrap_or(lines[0].size)) * 0.75
        } else {
            let gap = match (lines[i - 1].keep, lines[i].keep) {
                (Some(a), Some(b)) if b == a + 1 && change.leading == block.leading => block.lines[b].base - block.lines[a].base,
                _ => change.leading * lines[i].size,
            };
            lines[i - 1].base + gap
        };
        let ends_paragraph = new.get(lines[i].end).is_none_or(|c| c.0 == '\n');
        let line = &mut lines[i];
        line.base = base;
        if let Some(k) = line.keep {
            line.x = block.lines[k].x;
            continue;
        }
        match change.align {
            TextAlign::Left => {}
            TextAlign::Center => line.x = (room - line.width) / 2.0,
            TextAlign::Right => line.x = room - line.width,
            TextAlign::Justify => {
                let gaps = new[line.start..line.end].iter().filter(|c| c.0 == ' ').count();
                let slack = room - line.x - line.width;
                if !ends_paragraph && gaps > 0 && slack > 0.0 {
                    line.stretch = slack / gaps as f32;
                    line.width += slack;
                }
            }
        }
    }
    lines
}

/// Display rectangle around a paragraph, as it is or as changed.
pub fn bounds(page: &PageObjects, block: &TextBlock, change: Option<&TextChange>) -> [f32; 4] {
    let original;
    let change = match change {
        Some(change) => change,
        None => {
            original = block.change();
            &original
        }
    };
    let lines = layout(page, block, change);
    let (mut x0, mut x1) = (f32::MAX, f32::MIN);
    for line in &lines {
        x0 = x0.min(line.x);
        x1 = x1.max(line.x + line.width);
    }
    // The room a heading has is not part of it.
    if let Some(width) = change.width.filter(|w| change.align != TextAlign::Left || Some(*w) != block.width) {
        x0 = x0.min(0.0);
        x1 = x1.max(width);
    }
    let (first, last) = (&lines[0], &lines[lines.len() - 1]);
    let (y0, y1) = (first.base - ASCENT * first.size, last.base + DESCENT * last.size);
    x1 = x1.max(x0 + 2.0);
    let corners = [block.place(x0, y0), block.place(x1, y0), block.place(x1, y1), block.place(x0, y1)];
    let min = |k: usize| corners.iter().map(|c| c[k]).fold(f32::MAX, f32::min);
    let max = |k: usize| corners.iter().map(|c| c[k]).fold(f32::MIN, f32::max);
    [min(0), min(1), max(0) - min(0), max(1) - min(1)]
}

/// A piece of a line written in one go.
#[derive(Clone, Debug, PartialEq)]
pub struct Piece {
    pub text: String,
    pub style: Style,
    pub pen: Pen,
    pub x: f32,
}

/// Splits a line into pieces of one style and font, and wherever the spacing is not what the font would do.
pub fn pieces(page: &PageObjects, block: &TextBlock, chars: &[(char, Style)], advances: &[f32], line: &LaidLine) -> Vec<Piece> {
    let mut out: Vec<Piece> = Vec::new();
    let mut x = line.x;
    // Where the font itself would put the next character of the open piece.
    let mut expected: Option<f32> = None;
    let mut spaced = true;
    for ((c, style), advance) in chars[line.start..line.end].iter().zip(line_advances(block, line, advances, chars)) {
        if *c == SOFT_BREAK {
            continue;
        }
        let pen = page.pen(style, *c);
        let loose = if spaced { 0.004 } else { 0.02 } * style.size;
        match (out.last_mut(), expected) {
            (Some(piece), Some(at)) if piece.style == *style && piece.pen == pen && (at - x).abs() <= loose => piece.text.push(*c),
            _ => {
                expected = Some(x);
                out.push(Piece { text: c.to_string(), style: *style, pen, x });
            }
        }
        expected = expected.map(|at| at + page.advance(style, *c));
        spaced = *c == ' ';
        x += advance;
    }
    out.retain(|p| !p.text.trim().is_empty());
    out
}

/// Display rectangles covering a character range of a laid-out paragraph, one per line.
pub fn range_rects(page: &PageObjects, block: &TextBlock, change: &TextChange, range: std::ops::Range<usize>) -> Vec<[f32; 4]> {
    let chars = change.rich.chars();
    let advances = advances(page, block, change);
    let mut out = Vec::new();
    for line in layout(page, block, change) {
        let (from, to) = (range.start.max(line.start), range.end.min(line.end));
        if from >= to {
            continue;
        }
        let room = line_advances(block, &line, &advances, &chars);
        let x0 = line.x + room[..from - line.start].iter().sum::<f32>();
        let x1 = x0 + room[from - line.start..to - line.start].iter().sum::<f32>();
        let (a, b) = (block.place(x0, line.base - ASCENT * line.size), block.place(x1, line.base + DESCENT * line.size));
        out.push([a[0].min(b[0]), a[1].min(b[1]), (b[0] - a[0]).abs(), (b[1] - a[1]).abs()]);
    }
    out
}
