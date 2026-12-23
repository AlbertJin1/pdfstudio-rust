//! Text with mixed styles, and how it breaks into lines.

use ab_glyph::{Font, FontRef};
use serde::{Deserialize, Serialize};

use super::Rgb;
use crate::fonts;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Align {
    #[default]
    Left,
    Center,
    Right,
    Justify,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum VAlign {
    #[default]
    Top,
    Middle,
    Bottom,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum List {
    #[default]
    None,
    Bullets,
    Numbers,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Effect {
    #[default]
    None,
    Outline,
    Highlight(Rgb),
    /// Outline with its filling moved aside.
    Splice(Rgb),
    Echo(Rgb),
    Glitch(Rgb, Rgb),
    /// Letters that stand out from the page.
    Block(Rgb),
    /// A thick edge around the letters, like a cut-out sticker.
    Sticker(Rgb),
    Neon(Rgb),
}

/// One layer of letters of an effect. Lengths are shares of the letter size.
#[derive(Clone, Copy, Debug)]
pub struct Pass {
    pub shift: [f32; 2],
    /// None for the colour of the text itself.
    pub color: Option<Rgb>,
    pub alpha: f32,
    /// Width of the outline; none for filled letters.
    pub line: Option<f32>,
}

impl Effect {
    /// Letters to draw, from back to front.
    pub fn passes(&self, bent: bool) -> Vec<Pass> {
        let plain = Pass { shift: [0.0; 2], color: None, alpha: 1.0, line: None };
        let back = |shift: [f32; 2], c: Rgb, alpha: f32| Pass { shift, color: Some(c), alpha, line: None };
        match *self {
            // A marker cannot follow an arc, so it goes round the letters there.
            Effect::Highlight(c) if bent => vec![Pass { color: Some(c), line: Some(0.3), ..plain }, plain],
            Effect::None | Effect::Highlight(_) => vec![plain],
            Effect::Outline => vec![Pass { line: Some(0.028), ..plain }],
            Effect::Splice(c) => vec![back([0.045, 0.045], c, 1.0), Pass { line: Some(0.024), ..plain }],
            Effect::Echo(c) => vec![back([0.12, 0.12], c, 0.28), back([0.06, 0.06], c, 0.6), plain],
            Effect::Glitch(a, b) => vec![back([-0.028, -0.012], a, 1.0), back([0.03, 0.016], b, 1.0), plain],
            Effect::Block(c) => (1..=9).rev().map(|i| back([i as f32 * 0.011, i as f32 * 0.011], c, 1.0)).chain([plain]).collect(),
            Effect::Sticker(c) => vec![Pass { color: Some(c), line: Some(0.17), ..plain }, plain],
            Effect::Neon(c) => vec![(0.22, 0.12), (0.14, 0.22), (0.07, 0.5)].into_iter().map(|(w, alpha)| Pass { color: Some(c), alpha, line: Some(w), ..plain }).chain([plain]).collect(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Style {
    pub font: String,
    pub size: f32,
    pub color: Rgb,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strike: bool,
}

impl Default for Style {
    fn default() -> Self {
        Self { font: "Arial".into(), size: 36.0, color: [30, 32, 40], bold: false, italic: false, underline: false, strike: false }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
pub struct Run {
    pub text: String,
    pub style: Style,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Text {
    /// Never empty; an empty text keeps its style in an empty run.
    pub runs: Vec<Run>,
    pub align: Align,
    pub valign: VAlign,
    /// Line height as a multiple of the letter size.
    pub leading: f32,
    /// Room between letters in thousandths of their size.
    pub spacing: f32,
    pub list: List,
    /// Extra room between paragraphs.
    pub gap: f32,
    pub pad: f32,
    pub effect: Effect,
    /// Bends the lines into an arc: 1 is nearly a circle, negative ones open to the top.
    pub curve: f32,
}

impl Default for Text {
    fn default() -> Self {
        Self { runs: vec![Run::default()], align: Align::Left, valign: VAlign::Top, leading: 1.2, spacing: 0.0, list: List::None, gap: 0.0, pad: 0.0, effect: Effect::None, curve: 0.0 }
    }
}

/// Which font file a letter comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FaceId {
    Bundled(bool, bool, bool),
    System(u16, bool, bool),
}

#[derive(Clone, Copy)]
pub struct Face {
    pub id: FaceId,
    pub font: &'static FontRef<'static>,
    /// Slanted by the program, because the family has no italic.
    pub skew: bool,
}

impl Face {
    pub fn bytes(&self) -> &'static [u8] {
        match self.id {
            FaceId::Bundled(serif, bold, italic) => fonts::bytes_for(serif, bold, italic),
            FaceId::System(i, bold, italic) => fonts::system_bytes(i, bold, italic).unwrap_or(fonts::SANS_REGULAR),
        }
    }

    pub fn em(&self) -> f32 {
        self.font.units_per_em().unwrap_or(2048.0)
    }

    /// Width of a letter for size 1.
    pub fn advance(&self, ch: char) -> f32 {
        self.font.h_advance_unscaled(self.font.glyph_id(ch)) / self.em()
    }

    pub fn has(&self, ch: char) -> bool {
        self.font.glyph_id(ch).0 != 0
    }
}

pub const SKEW: f32 = 0.21;

pub fn face(style: &Style) -> Face {
    let (bold, italic) = (style.bold, style.italic);
    if style.font != "Arial" && style.font != "Times New Roman" {
        if let Some(i) = fonts::system_named(&style.font) {
            if let Some(font) = fonts::system_ref(i, bold, italic) {
                return Face { id: FaceId::System(i, bold, italic), font, skew: italic && !fonts::system_italic(i) };
            }
        }
    }
    let serif = style.font == "Times New Roman";
    let real = italic && !serif;
    Face { id: FaceId::Bundled(serif, bold, real), font: fonts::font_ref(serif, bold, real), skew: italic && serif }
}

#[derive(Clone, Copy)]
pub struct Glyph {
    pub ch: char,
    pub run: usize,
    pub x: f32,
    /// Room the letter takes, with letter spacing.
    pub advance: f32,
    pub face: Face,
}

pub struct TextLine {
    /// Characters of the line. A line break is not part of it, spaces at which it was broken are.
    pub start: usize,
    pub end: usize,
    pub x: f32,
    /// Without spaces at the end.
    pub width: f32,
    pub top: f32,
    pub height: f32,
    pub base: f32,
    pub glyphs: Vec<Glyph>,
    /// Bullet or number in front, with its position and the run it takes its style from.
    pub marker: Option<(String, f32, usize)>,
}

pub struct Layout {
    pub lines: Vec<TextLine>,
    pub height: f32,
    /// Radius (negative for arcs that open to the top), middle and reference line of bent text.
    pub bend: Option<(f32, f32, f32)>,
}

/// Where a letter goes: place of its middle on the base line, and its turn in radians.
#[derive(Clone, Copy)]
pub struct Spot {
    pub at: [f32; 2],
    pub turn: f32,
}

impl Layout {
    /// Place of a letter whose middle would be at `x` on a straight base line at `y`.
    pub fn spot(&self, x: f32, y: f32) -> Spot {
        let Some((r, middle, line)) = self.bend else { return Spot { at: [x, y], turn: 0.0 } };
        // Every line keeps the distances of its letters on its own circle.
        let base = self.lines.iter().map(|l| l.base).min_by(|a, b| (a - y).abs().total_cmp(&(b - y).abs())).unwrap_or(line);
        let turn = (x - middle) / (r - (base - line));
        let (s, c) = turn.sin_cos();
        // Lines further down lie on a smaller circle, or on a larger one when the arc opens to the top.
        let r = r - (y - line);
        Spot { at: [middle + r * s, y + r * (1.0 - c)], turn }
    }

    pub fn line_of(&self, index: usize) -> usize {
        self.lines.iter().rposition(|l| l.start <= index).unwrap_or(0)
    }

    pub fn x_of(&self, index: usize) -> f32 {
        let line = &self.lines[self.line_of(index)];
        match line.glyphs.get(index - line.start) {
            Some(g) => g.x,
            None => line.glyphs.last().map(|g| g.x + g.advance).unwrap_or(line.x),
        }
    }

    /// Caret position nearest to a point.
    pub fn index_at(&self, x: f32, y: f32) -> usize {
        let line = self.lines.iter().position(|l| y < l.top + l.height).unwrap_or(self.lines.len() - 1);
        self.index_in(line, x)
    }

    pub fn index_in(&self, line: usize, x: f32) -> usize {
        let l = &self.lines[line];
        let inside = l.glyphs.iter().position(|g| x < g.x + g.advance / 2.0).unwrap_or(l.glyphs.len());
        // The place behind the space at a break belongs to the next line.
        let wrapped = self.lines.get(line + 1).is_some_and(|n| n.start == l.end);
        l.start + if wrapped && inside == l.glyphs.len() { inside.saturating_sub(1) } else { inside }
    }
}

impl Text {
    pub fn plain(text: &str, style: Style) -> Text {
        Text { runs: vec![Run { text: text.into(), style }], ..Default::default() }
    }

    pub fn string(&self) -> String {
        self.runs.iter().map(|r| r.text.as_str()).collect()
    }

    pub fn is_empty(&self) -> bool {
        self.runs.iter().all(|r| r.text.is_empty())
    }

    pub fn style(&self) -> &Style {
        &self.runs[0].style
    }

    pub fn chars(&self) -> Vec<(char, Style)> {
        self.runs.iter().flat_map(|r| r.text.chars().map(|c| (c, r.style.clone()))).collect()
    }

    /// Puts edited characters back; `rest` is the style of a text that has become empty.
    pub fn set_chars(&mut self, chars: &[(char, Style)], rest: &Style) {
        self.runs.clear();
        for (c, style) in chars {
            match self.runs.last_mut() {
                Some(run) if run.style == *style => run.text.push(*c),
                _ => self.runs.push(Run { text: c.to_string(), style: style.clone() }),
            }
        }
        if self.runs.is_empty() {
            self.runs.push(Run { text: String::new(), style: rest.clone() });
        }
    }

    pub fn restyle(&mut self, mut f: impl FnMut(&mut Style)) {
        self.runs.iter_mut().for_each(|r| f(&mut r.style));
    }

    pub fn scale(&mut self, k: f32) {
        self.restyle(|s| s.size *= k);
        self.pad *= k;
        self.gap *= k;
    }

    pub fn height(&self, width: f32) -> f32 {
        self.layout(width).height
    }

    /// Breaks the text into lines for a box of this width, padding included. Without a fixed height the text starts at the top.
    pub fn layout(&self, width: f32) -> Layout {
        // Bent text stays on the lines its writer made.
        let bent = self.curve.abs() > 0.005;
        let room = if bent { 1e6 } else { (width - 2.0 * self.pad).max(1.0) };
        let faces: Vec<Face> = self.runs.iter().map(|r| face(&r.style)).collect();
        let spare = Face { id: FaceId::Bundled(false, false, false), font: fonts::sans_regular(), skew: false };
        let mut glyphs: Vec<Glyph> = Vec::new();
        for (run, r) in self.runs.iter().enumerate() {
            for ch in r.text.chars() {
                let face = if faces[run].has(ch) || ch == '\n' { faces[run] } else { spare };
                let advance = if ch == '\n' { 0.0 } else { (face.advance(ch) + self.spacing / 1000.0) * r.style.size };
                glyphs.push(Glyph { ch, run, x: 0.0, advance, face });
            }
        }
        let mut lines = Vec::new();
        let (mut y, mut start, mut number) = (self.pad, 0, 0);
        loop {
            let end = glyphs[start..].iter().position(|g| g.ch == '\n').map(|i| start + i).unwrap_or(glyphs.len());
            let lead = glyphs.get(start).map(|g| g.run).unwrap_or(self.runs.len() - 1);
            let indent = if self.list == List::None { 0.0 } else { (self.runs[lead].style.size * 1.25).min(room * 0.6) };
            number += 1;
            let mut at = start;
            loop {
                // As many characters as fit, broken behind the last space if there is one.
                let (mut to, mut w, mut space) = (at, 0.0, None);
                while to < end {
                    let g = &glyphs[to];
                    if g.ch == ' ' {
                        space = Some(to + 1);
                    } else if w + g.advance > room - indent + 0.02 && to > at {
                        to = space.unwrap_or(to);
                        break;
                    }
                    w += g.advance;
                    to += 1;
                }
                let mut line: Vec<Glyph> = glyphs[at..to].to_vec();
                let solid = line.iter().rposition(|g| g.ch != ' ').map(|i| i + 1).unwrap_or(0);
                let used: f32 = line[..solid].iter().map(|g| g.advance).sum();
                let free = if bent { width - 2.0 * self.pad - indent } else { room - indent } - used;
                let offset = match self.align {
                    _ if bent => free / 2.0,
                    Align::Center => free / 2.0,
                    Align::Right => free,
                    _ => 0.0,
                };
                let gaps = line[..solid].iter().filter(|g| g.ch == ' ').count();
                let stretch = if self.align == Align::Justify && to < end && gaps > 0 { free / gaps as f32 } else { 0.0 };
                let mut x = self.pad + indent + offset;
                let left = x;
                let (mut size, mut up, mut down) = (0.0f32, 0.0f32, 0.0f32);
                let mut measure = |run: usize, face: &Face| {
                    let s = self.runs[run].style.size;
                    size = size.max(s);
                    up = up.max(face.font.ascent_unscaled() / face.em() * s);
                    down = down.max(-face.font.descent_unscaled() / face.em() * s);
                };
                for (i, g) in line.iter_mut().enumerate() {
                    measure(g.run, &g.face);
                    if g.ch == ' ' && i < solid {
                        g.advance += stretch;
                    }
                    g.x = x;
                    x += g.advance;
                }
                if line.is_empty() {
                    measure(lead, &faces[lead]);
                }
                let height = size * self.leading;
                let marker = (self.list != List::None && at == start && end > start).then(|| {
                    let text = if self.list == List::Bullets { "•".to_string() } else { format!("{number}.") };
                    (text, left - indent, lead)
                });
                lines.push(TextLine { start: at, end: to, x: left, width: used, top: y, height, base: y + (height - up - down) / 2.0 + up, glyphs: line, marker });
                y += height;
                at = to;
                if at >= end {
                    break;
                }
            }
            if end >= glyphs.len() {
                break;
            }
            start = end + 1;
            y += self.gap;
        }
        let mut out = Layout { lines, height: y + self.pad, bend: None };
        if bent && out.lines.iter().any(|l| l.width > 1.0) {
            let turn = self.curve.clamp(-1.0, 1.0) * 6.0;
            let (first, last) = (out.lines[0].base, out.lines.last().map(|l| l.base).unwrap_or(0.0));
            // No line goes further round than the bend says. Lines further down lie on smaller circles, or on
            // larger ones when the arc opens to the top.
            let r = out.lines.iter().map(|l| l.width / turn.abs() + turn.signum() * (l.base - first)).fold(1.0, f32::max) * turn.signum();
            // The arc needs room below or above the straight lines.
            let sag = |l: &TextLine| {
                let own = (r - (l.base - first)).abs();
                own * (1.0 - (l.width / own / 2.0).min(std::f32::consts::PI).cos()) - if r > 0.0 { last - l.base } else { l.base - first }
            };
            let sag = out.lines.iter().map(sag).fold(0.0, f32::max);
            if r < 0.0 {
                for l in &mut out.lines {
                    l.top += sag;
                    l.base += sag;
                }
            }
            out.height += sag;
            out.bend = Some((r, width / 2.0, out.lines[0].base));
        }
        out
    }

    /// How wide the arc of bent text is.
    pub fn bent_width(&self) -> Option<f32> {
        let layout = self.layout(1000.0);
        let (r, ..) = layout.bend?;
        let wide = |l: &TextLine| {
            let own = (r - (l.base - layout.lines[0].base)).abs();
            2.0 * (own + self.style().size) * ((l.width / own).min(std::f32::consts::PI) / 2.0).sin()
        };
        Some(layout.lines.iter().map(wide).fold(0.0, f32::max) + 2.0 * self.pad)
    }

    /// Where the text starts in a box of a given height.
    pub fn top(&self, layout: &Layout, height: f32) -> f32 {
        match self.valign {
            VAlign::Top => 0.0,
            VAlign::Middle => (height - layout.height) / 2.0,
            VAlign::Bottom => height - layout.height,
        }
    }
}
