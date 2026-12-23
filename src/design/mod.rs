//! Slides and other designs: the document, its layers and everything that can be placed on a slide.
//!
//! Lengths are in design units (pixels of the chosen size). `Design::pt` converts them to printer's points.

pub mod art;
pub mod chart;
mod fresh;
pub mod handout;
pub mod icons;
pub mod library;
pub mod merge;
pub mod parts;
pub mod pdf;
pub mod pptx;
pub mod pptx_in;
pub mod premium;
pub mod qr;
pub mod raster;
pub mod render;
pub mod shape;
pub mod show;
pub mod store;
pub mod svg;
pub mod templates;
pub mod text;

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};

use image::RgbaImage;
use serde::{Deserialize, Serialize};

pub use shape::ShapeKind;
pub use text::{Align, Effect, List, Run, Style, Text, VAlign};

pub type Rgb = [u8; 3];
pub type P = [f32; 2];

/// A number no other slide or layer has, also across files.
pub fn new_id() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let _ = NEXT.compare_exchange(0, crate::util::now_millis() as u64 * 1000, Ordering::Relaxed, Ordering::Relaxed);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, Default)]
pub enum Fill {
    #[default]
    None,
    Solid(Rgb),
    Gradient {
        from: Rgb,
        to: Rgb,
        angle: f32,
        radial: bool,
    },
    /// Marks of one colour on another. The size is the distance from one mark to the next.
    Pattern {
        pattern: Pattern,
        ink: Rgb,
        paper: Rgb,
        size: f32,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Pattern {
    #[default]
    Dots,
    Stripes,
    Lines,
    Grid,
    Checks,
    Zigzag,
    Waves,
    Crosses,
    Triangles,
    Confetti,
}

impl Pattern {
    /// Name, and the pattern of PowerPoint that comes closest.
    pub const ALL: [(Pattern, &'static str, &'static str); 10] = [
        (Pattern::Dots, "Dots", "pct20"),
        (Pattern::Stripes, "Stripes", "wdUpDiag"),
        (Pattern::Lines, "Lines", "dkHorz"),
        (Pattern::Grid, "Grid", "lgGrid"),
        (Pattern::Checks, "Checks", "lgCheck"),
        (Pattern::Zigzag, "Zigzag", "zigZag"),
        (Pattern::Waves, "Waves", "wave"),
        (Pattern::Crosses, "Crosses", "dotGrid"),
        (Pattern::Triangles, "Triangles", "solidDmnd"),
        (Pattern::Confetti, "Confetti", "lgConfetti"),
    ];
}

impl Fill {
    pub fn first(&self) -> Option<Rgb> {
        match self {
            Fill::None => None,
            Fill::Solid(c) => Some(*c),
            Fill::Gradient { from, .. } => Some(*from),
            Fill::Pattern { paper, .. } => Some(*paper),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Dash {
    #[default]
    Solid,
    Dashed,
    Dotted,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, Default)]
pub struct Border {
    pub width: f32,
    pub color: Rgb,
    pub dash: Dash,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Shadow {
    pub x: f32,
    pub y: f32,
    pub blur: f32,
    pub color: Rgb,
    pub alpha: f32,
}

impl Default for Shadow {
    fn default() -> Self {
        Self { x: 0.0, y: 10.0, blur: 24.0, color: [0, 0, 0], alpha: 0.3 }
    }
}

/// Colour corrections of a picture, each from -1 to 1.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, Default)]
pub struct Adjust {
    pub brightness: f32,
    pub contrast: f32,
    pub saturation: f32,
    pub warmth: f32,
    pub fade: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Picture {
    /// Name of the picture in the file; empty for a frame that waits for one.
    pub asset: String,
    /// Part of the picture that is shown: left, top, width and height as fractions.
    pub crop: [f32; 4],
    pub mask: ShapeKind,
    pub radius: f32,
    pub border: Border,
    pub adjust: Adjust,
}

impl Default for Picture {
    fn default() -> Self {
        Self { asset: String::new(), crop: [0.0, 0.0, 1.0, 1.0], mask: ShapeKind::Rect, radius: 0.0, border: Border::default(), adjust: Adjust::default() }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Shape {
    pub kind: ShapeKind,
    pub fill: Fill,
    pub border: Border,
    /// Corner radius of rectangles.
    pub radius: f32,
    pub text: Text,
    /// Outline of its own (in fractions of the box) instead of one of the kinds.
    pub path: shape::Path,
    /// What a QR code says; its outline is in `path`. A radius above 0 means round dots.
    pub code: String,
}

impl Shape {
    pub fn outline(&self, w: f32, h: f32) -> shape::Path {
        if self.path.is_empty() { shape::outline(self.kind, w, h, self.radius) } else { shape::map(&self.path, |p| [p[0] * w, p[1] * h]) }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Tip {
    #[default]
    None,
    Arrow,
    Circle,
    Bar,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Line {
    pub stroke: Border,
    pub start: Tip,
    pub end: Tip,
    pub way: Way,
}

/// How a line gets from one end to the other.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Way {
    #[default]
    Straight,
    Elbow,
    /// Always leaves up or down, as in a tree.
    Tree,
    /// Sideways, then one corner.
    Corner,
    Curve,
    Arc,
}

impl Way {
    pub const ALL: [(Way, &'static str); 6] = [(Way::Straight, "Straight"), (Way::Elbow, "With corners"), (Way::Tree, "Corners, up and down"), (Way::Corner, "One corner"), (Way::Curve, "Curved"), (Way::Arc, "Arc")];
}

/// The run of a line inside its box, which is turned by `angle`.
pub fn line_path(way: Way, w: f32, h: f32, angle: f32) -> shape::Path {
    use shape::Seg;
    let y = h / 2.0;
    let (sin, cos) = angle.to_radians().sin_cos();
    let (dx, dy) = (w * cos, w * sin);
    // Corners follow the edges of the slide, however the line lies.
    let turned = |p: P| [p[0] * cos + p[1] * sin, y - p[0] * sin + p[1] * cos];
    let [a, b] = if dx.abs() >= dy.abs() && way != Way::Tree { [[dx / 2.0, 0.0], [dx / 2.0, dy]] } else { [[0.0, dy / 2.0], [dx, dy / 2.0]] }.map(turned);
    let (start, end) = ([0.0, y], [w, y]);
    match way {
        Way::Straight => vec![Seg::Move(start), Seg::Line(end)],
        Way::Corner => vec![Seg::Move(start), Seg::Line(turned([dx, 0.0])), Seg::Line(end)],
        Way::Elbow | Way::Tree => vec![Seg::Move(start), Seg::Line(a), Seg::Line(b), Seg::Line(end)],
        Way::Curve => vec![Seg::Move(start), Seg::Curve(a, b, end)],
        Way::Arc => vec![Seg::Move(start), Seg::Curve([w * 0.25, y - w * 0.32], [w * 0.75, y - w * 0.32], end)],
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct IconArt {
    pub name: String,
    pub color: Rgb,
    /// Line width on the 24-unit grid of the icon.
    pub weight: f32,
}

/// A stroke of the pen; the points are fractions of the box.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Ink {
    pub points: Vec<P>,
    pub color: Rgb,
    pub width: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Table {
    pub rows: Vec<Vec<String>>,
    /// Shares of the width.
    pub columns: Vec<f32>,
    pub style: Style,
    pub align: Align,
    pub header: bool,
    pub header_fill: Rgb,
    pub header_ink: Rgb,
    pub fill: Rgb,
    /// Every second row.
    pub band: Rgb,
    pub lines: Rgb,
    pub line_width: f32,
}

impl Table {
    /// Left edge and width of a column, as fractions.
    pub fn column(&self, c: usize) -> (f32, f32) {
        let sum: f32 = self.columns.iter().sum::<f32>().max(0.001);
        (self.columns[..c].iter().sum::<f32>() / sum, self.columns[c] / sum)
    }

    /// A cell as text with the look of the table.
    pub fn cell(&self, r: usize, c: usize) -> Text {
        let mut style = self.style.clone();
        if self.header && r == 0 {
            style.bold = true;
            style.color = self.header_ink;
        }
        Text { align: self.align, valign: VAlign::Middle, pad: self.style.size * 0.45, leading: 1.15, ..Text::plain(self.rows[r].get(c).map(String::as_str).unwrap_or(""), style) }
    }

    /// Row heights: equal, but never too small for their text.
    pub fn heights(&self, w: f32, h: f32) -> Vec<f32> {
        let need: Vec<f32> = (0..self.rows.len()).map(|r| (0..self.columns.len()).map(|c| self.cell(r, c).height(self.column(c).1 * w)).fold(self.style.size * 1.6, f32::max)).collect();
        let total: f32 = need.iter().sum();
        let spare = ((h - total) / need.len().max(1) as f32).max(0.0);
        need.iter().map(|n| n + spare).collect()
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Kind {
    Text(Text),
    Shape(Shape),
    Line(Line),
    Picture(Picture),
    Icon(IconArt),
    Ink(Ink),
    Table(Table),
    Chart(chart::Chart),
}

/// How a layer comes in while presenting.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Entrance {
    #[default]
    None,
    Fade,
    Rise,
    Pan,
    Pop,
    Drop,
    FromRight,
    Shrink,
    Spin,
    Wipe,
}

impl Entrance {
    pub const ALL: [(Entrance, &'static str); 10] = [
        (Entrance::None, "None"),
        (Entrance::Fade, "Fade in"),
        (Entrance::Rise, "Rise"),
        (Entrance::Drop, "Drop"),
        (Entrance::Pan, "From the left"),
        (Entrance::FromRight, "From the right"),
        (Entrance::Pop, "Pop"),
        (Entrance::Shrink, "Shrink"),
        (Entrance::Spin, "Spin"),
        (Entrance::Wipe, "Wipe"),
    ];
}

/// Movement of a layer that never stops while its slide is shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Motion {
    #[default]
    None,
    Pulse,
    Float,
    Sway,
    Spin,
    Blink,
}

impl Motion {
    pub const ALL: [(Motion, &'static str); 6] = [(Motion::None, "None"), (Motion::Pulse, "Pulse"), (Motion::Float, "Float"), (Motion::Sway, "Sway"), (Motion::Spin, "Turn"), (Motion::Blink, "Glow")];
}

/// One layer of a slide.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Item {
    pub id: u64,
    pub name: String,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    /// Degrees, clockwise.
    pub angle: f32,
    pub opacity: f32,
    pub flip: [bool; 2],
    pub locked: bool,
    pub hidden: bool,
    pub group: Option<u64>,
    pub shadow: Option<Shadow>,
    pub entrance: Entrance,
    /// Waits for a click before it comes in.
    pub on_click: bool,
    /// Seconds until it comes in.
    pub delay: f32,
    pub motion: Motion,
    pub link: String,
    pub kind: Kind,
}

impl Default for Item {
    fn default() -> Self {
        Self::new(0.0, 0.0, 100.0, 100.0, Kind::Shape(Shape::default()))
    }
}

impl Item {
    pub fn new(x: f32, y: f32, w: f32, h: f32, kind: Kind) -> Self {
        Self { id: new_id(), name: String::new(), x, y, w, h, angle: 0.0, opacity: 1.0, flip: [false; 2], locked: false, hidden: false, group: None, shadow: None, entrance: Entrance::None, on_click: false, delay: 0.0, motion: Motion::None, link: String::new(), kind }
    }

    /// Name in the layer list.
    pub fn label(&self) -> String {
        if !self.name.is_empty() {
            return self.name.clone();
        }
        let words = |t: &Text| {
            let plain = t.string();
            let line = plain.trim().lines().next().unwrap_or("").to_string();
            (!line.is_empty()).then(|| line.chars().take(40).collect::<String>())
        };
        match &self.kind {
            Kind::Text(t) => words(t).unwrap_or_else(|| "Text".into()),
            Kind::Shape(s) if !s.code.is_empty() => "QR code".into(),
            Kind::Shape(s) => words(&s.text).unwrap_or_else(|| if s.path.is_empty() { s.kind.label() } else { "Drawing" }.into()),
            Kind::Line(_) => "Line".into(),
            Kind::Picture(p) => if p.asset.is_empty() { "Picture frame" } else { "Picture" }.into(),
            Kind::Icon(i) => format!("Icon: {}", i.name),
            Kind::Ink(_) => "Drawing".into(),
            Kind::Table(_) => "Table".into(),
            Kind::Chart(_) => "Chart".into(),
        }
    }

    pub fn center(&self) -> P {
        [self.x + self.w / 2.0, self.y + self.h / 2.0]
    }

    /// A point given relative to the top left corner of the unturned box, on the slide.
    pub fn place(&self, p: P) -> P {
        let c = self.center();
        let (s, k) = self.angle.to_radians().sin_cos();
        let (x, y) = (p[0] - self.w / 2.0, p[1] - self.h / 2.0);
        [c[0] + x * k - y * s, c[1] + x * s + y * k]
    }

    /// The other way round: a point of the slide relative to the unturned box.
    pub fn local(&self, p: P) -> P {
        let c = self.center();
        let (s, k) = self.angle.to_radians().sin_cos();
        let (x, y) = (p[0] - c[0], p[1] - c[1]);
        [x * k + y * s + self.w / 2.0, y * k - x * s + self.h / 2.0]
    }

    pub fn corners(&self) -> [P; 4] {
        [[0.0, 0.0], [self.w, 0.0], [self.w, self.h], [0.0, self.h]].map(|p| self.place(p))
    }

    /// Upright box around the layer: left, top, right, bottom.
    pub fn bounds(&self) -> [f32; 4] {
        bounds_of(&self.corners())
    }

    /// The text that is typed into this layer.
    pub fn text(&self) -> Option<&Text> {
        match &self.kind {
            Kind::Text(t) => Some(t),
            Kind::Shape(s) => Some(&s.text),
            _ => None,
        }
    }

    pub fn text_mut(&mut self) -> Option<&mut Text> {
        match &mut self.kind {
            Kind::Text(t) => Some(t),
            Kind::Shape(s) => Some(&mut s.text),
            _ => None,
        }
    }

    /// Makes boxes as high as their content where the content decides.
    pub fn fit(&mut self) {
        match &self.kind {
            Kind::Text(t) => {
                // Bent text decides about the width too.
                if let Some(w) = t.bent_width() {
                    self.x += (self.w - w) / 2.0;
                    self.w = w;
                }
                let Kind::Text(t) = &self.kind else { return };
                self.set_height(t.height(self.w));
            }
            Kind::Table(t) => {
                let need: f32 = t.heights(self.w, 0.0).iter().sum();
                if need > self.h {
                    self.set_height(need);
                }
            }
            _ => {}
        }
    }

    /// Bent text as it is shown while somebody types in it: straight, with its lines in one piece.
    pub fn straight(&self) -> Item {
        let mut out = self.clone();
        if let Kind::Text(t) = &mut out.kind
            && t.curve != 0.0
        {
            t.curve = 0.0;
            let w = t.layout(1e6).lines.iter().map(|l| l.width).fold(0.0, f32::max) + t.style().size;
            out.x += (out.w - w) / 2.0;
            out.w = w;
        }
        out
    }

    /// Changes the height and keeps the top left corner where it is, also when the layer is turned.
    fn set_height(&mut self, h: f32) {
        if (h - self.h).abs() < 0.01 {
            return;
        }
        let corner = self.place([0.0, 0.0]);
        self.h = h;
        let now = self.place([0.0, 0.0]);
        self.x += corner[0] - now[0];
        self.y += corner[1] - now[1];
    }

    /// Makes the layer larger or smaller with everything in it, around a point of the slide.
    pub fn scale(&mut self, k: f32, around: P) {
        self.x = around[0] + (self.x - around[0]) * k;
        self.y = around[1] + (self.y - around[1]) * k;
        self.w *= k;
        self.h *= k;
        if let Some(s) = &mut self.shadow {
            s.x *= k;
            s.y *= k;
            s.blur *= k;
        }
        match &mut self.kind {
            Kind::Text(t) => t.scale(k),
            Kind::Shape(s) => {
                s.text.scale(k);
                s.radius *= k;
                s.border.width *= k;
                if let Fill::Pattern { size, .. } = &mut s.fill {
                    *size *= k;
                }
            }
            Kind::Line(l) => l.stroke.width *= k,
            Kind::Picture(p) => {
                p.radius *= k;
                p.border.width *= k;
            }
            Kind::Icon(_) => {}
            Kind::Ink(i) => i.width *= k,
            Kind::Table(t) => {
                t.style.size *= k;
                t.line_width *= k;
            }
            Kind::Chart(c) => c.size *= k,
        }
    }

    pub fn colors(&mut self, f: &mut dyn FnMut(&mut Rgb)) {
        fn fill(v: &mut Fill, f: &mut dyn FnMut(&mut Rgb)) {
            match v {
                Fill::None => {}
                Fill::Solid(c) => f(c),
                Fill::Gradient { from, to, .. } => {
                    f(from);
                    f(to);
                }
                Fill::Pattern { ink, paper, .. } => {
                    f(ink);
                    f(paper);
                }
            }
        }
        fn text(t: &mut Text, f: &mut dyn FnMut(&mut Rgb)) {
            t.runs.iter_mut().for_each(|r| f(&mut r.style.color));
            match &mut t.effect {
                Effect::None | Effect::Outline => {}
                Effect::Highlight(c) | Effect::Splice(c) | Effect::Echo(c) | Effect::Block(c) | Effect::Sticker(c) | Effect::Neon(c) => f(c),
                Effect::Glitch(a, b) => {
                    f(a);
                    f(b);
                }
            }
        }
        match &mut self.kind {
            Kind::Text(t) => text(t, f),
            Kind::Shape(s) => {
                fill(&mut s.fill, f);
                f(&mut s.border.color);
                text(&mut s.text, f);
            }
            Kind::Line(l) => f(&mut l.stroke.color),
            Kind::Picture(p) => f(&mut p.border.color),
            Kind::Icon(i) => f(&mut i.color),
            Kind::Ink(i) => f(&mut i.color),
            Kind::Table(t) => [&mut t.style.color, &mut t.header_fill, &mut t.header_ink, &mut t.fill, &mut t.band, &mut t.lines].into_iter().for_each(f),
            Kind::Chart(c) => {
                c.colors.iter_mut().for_each(&mut *f);
                f(&mut c.ink);
            }
        }
    }

    pub fn fonts(&mut self, f: &mut dyn FnMut(&mut String)) {
        match &mut self.kind {
            Kind::Text(t) => t.runs.iter_mut().for_each(|r| f(&mut r.style.font)),
            Kind::Shape(s) => s.text.runs.iter_mut().for_each(|r| f(&mut r.style.font)),
            Kind::Table(t) => f(&mut t.style.font),
            Kind::Chart(c) => f(&mut c.font),
            _ => {}
        }
    }
}

pub fn bounds_of(points: &[P]) -> [f32; 4] {
    points.iter().fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |b, p| [b[0].min(p[0]), b[1].min(p[1]), b[2].max(p[0]), b[3].max(p[1])])
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Transition {
    #[default]
    None,
    Fade,
    Slide,
    Push,
    Zoom,
    Morph,
    Wipe,
    Up,
    Uncover,
    Split,
    Blinds,
    Black,
}

impl Transition {
    pub const ALL: [(Transition, &'static str); 12] = [
        (Transition::None, "None"),
        (Transition::Fade, "Fade"),
        (Transition::Morph, "Match and move"),
        (Transition::Slide, "Slide over"),
        (Transition::Push, "Push"),
        (Transition::Up, "Push up"),
        (Transition::Uncover, "Uncover"),
        (Transition::Wipe, "Wipe"),
        (Transition::Split, "Open from the middle"),
        (Transition::Blinds, "Blinds"),
        (Transition::Zoom, "Zoom"),
        (Transition::Black, "Through black"),
    ];
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Slide {
    pub id: u64,
    pub fill: Fill,
    /// Picture that covers the slide, and how strongly it shows.
    pub picture: String,
    pub picture_alpha: f32,
    pub items: Vec<Item>,
    pub notes: String,
    pub transition: Transition,
    /// Goes on by itself after this many seconds; 0 waits for a click.
    pub seconds: f32,
    /// Left out while presenting.
    pub skip: bool,
}

impl Default for Slide {
    fn default() -> Self {
        Self { id: new_id(), fill: Fill::Solid([255; 3]), picture: String::new(), picture_alpha: 1.0, items: Vec::new(), notes: String::new(), transition: Transition::None, seconds: 0.0, skip: false }
    }
}

impl Slide {
    /// Copy with ids of its own.
    pub fn duplicate(&self) -> Slide {
        Slide { id: new_id(), items: fresh(&self.items), ..self.clone() }
    }

    pub fn item(&self, id: u64) -> Option<&Item> {
        self.items.iter().find(|i| i.id == id)
    }

    pub fn item_mut(&mut self, id: u64) -> Option<&mut Item> {
        self.items.iter_mut().find(|i| i.id == id)
    }

    pub fn colors(&mut self, f: &mut dyn FnMut(&mut Rgb)) {
        match &mut self.fill {
            Fill::None => {}
            Fill::Solid(c) => f(c),
            Fill::Gradient { from, to, .. } => {
                f(from);
                f(to);
            }
            Fill::Pattern { ink, paper, .. } => {
                f(ink);
                f(paper);
            }
        }
        self.items.iter_mut().for_each(|i| i.colors(f));
    }
}

/// Copies of layers with new ids and groups of their own.
pub fn fresh(items: &[Item]) -> Vec<Item> {
    let mut groups = HashMap::new();
    items.iter().map(|i| Item { id: new_id(), group: i.group.map(|g| *groups.entry(g).or_insert_with(new_id)), ..i.clone() }).collect()
}

/// The colours and fonts of a design: background, surface, text, quiet text, accent, second accent.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Look {
    pub colors: [Rgb; 6],
    pub heading: String,
    pub body: String,
}

impl Default for Look {
    fn default() -> Self {
        templates::look(0)
    }
}

/// A picture that belongs to a design.
pub struct Asset {
    pub bytes: Vec<u8>,
    pub size: [u32; 2],
    levels: OnceLock<Vec<RgbaImage>>,
}

impl Asset {
    pub fn jpeg(&self) -> bool {
        self.bytes.starts_with(&[0xff, 0xd8])
    }

    /// The picture, then copies of half the size each, so that small views are drawn quickly and smoothly.
    pub fn levels(&self) -> &[RgbaImage] {
        self.levels.get_or_init(|| {
            let mut out = vec![image::load_from_memory(&self.bytes).map(|i| i.to_rgba8()).unwrap_or_else(|_| RgbaImage::from_pixel(1, 1, image::Rgba([200, 200, 200, 255])))];
            while let Some(last) = out.last().filter(|l| l.width() > 128 && l.height() > 128) {
                out.push(image::imageops::resize(last, last.width() / 2, last.height() / 2, image::imageops::FilterType::Triangle));
            }
            out
        })
    }
}

pub type Assets = BTreeMap<String, Arc<Asset>>;

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Design {
    pub id: String,
    pub name: String,
    pub size: P,
    /// Points per unit.
    pub pt: f32,
    pub look: Look,
    pub slides: Vec<Slide>,
    /// Presenting starts again after the last slide.
    pub repeat: bool,
    /// Pictures the user added, newest first.
    pub uploads: Vec<String>,
    #[serde(skip)]
    pub assets: Assets,
}

impl Default for Design {
    fn default() -> Self {
        Self { id: format!("{:x}", new_id()), name: "Untitled design".into(), size: [1920.0, 1080.0], pt: 0.5, look: Look::default(), slides: vec![Slide::default()], repeat: false, uploads: Vec::new(), assets: Assets::new() }
    }
}

/// Everything undo brings back.
#[derive(Clone, PartialEq)]
pub struct State {
    pub size: P,
    pub pt: f32,
    pub look: Look,
    pub slides: Vec<Slide>,
}

impl Design {
    pub fn state(&self) -> State {
        State { size: self.size, pt: self.pt, look: self.look.clone(), slides: self.slides.clone() }
    }

    pub fn same_as(&self, s: &State) -> bool {
        self.size == s.size && self.pt == s.pt && self.look == s.look && self.slides == s.slides
    }

    pub fn restore(&mut self, s: State) {
        (self.size, self.pt, self.look, self.slides) = (s.size, s.pt, s.look, s.slides);
    }

    /// Adds a picture and returns its name in the design.
    pub fn add_picture(&mut self, bytes: &[u8], file: &str) -> anyhow::Result<String> {
        let (name, asset) = store::asset(bytes, file)?;
        self.assets.entry(name.clone()).or_insert_with(|| Arc::new(asset));
        Ok(name)
    }

    /// Pictures that are still needed.
    pub fn used(&self) -> BTreeSet<&str> {
        let mut out: BTreeSet<&str> = self.uploads.iter().map(String::as_str).collect();
        for slide in &self.slides {
            out.insert(&slide.picture);
            out.extend(slide.items.iter().filter_map(|i| if let Kind::Picture(p) = &i.kind { Some(p.asset.as_str()) } else { None }));
        }
        out.remove("");
        out
    }

    /// Changes colours and fonts everywhere they come from the present look.
    pub fn restyle(&mut self, look: Look) {
        self.relook(look);
        art::fill_missing(self);
    }

    /// The same without painting pictures. Returns their old and new names.
    pub fn relook(&mut self, look: Look) -> Vec<(String, String)> {
        let (old, new) = (std::mem::replace(&mut self.look, look.clone()), look);
        let renamed = art::rename(self, &old, &new);
        for slide in &mut self.slides {
            recolor(slide, &old, &new);
        }
        renamed
    }

    /// Changes the size and fits what is on the slides into it.
    pub fn resize(&mut self, size: P, pt: f32) {
        let k = (size[0] / self.size[0]).min(size[1] / self.size[1]);
        let (dx, dy) = ((size[0] - self.size[0] * k) / 2.0, (size[1] - self.size[1] * k) / 2.0);
        let old = self.size;
        for item in self.slides.iter_mut().flat_map(|s| &mut s.items) {
            let b = item.bounds();
            // What covers the whole slide goes on doing so.
            if b[0] <= 1.0 && b[1] <= 1.0 && b[2] >= old[0] - 1.0 && b[3] >= old[1] - 1.0 && item.angle == 0.0 {
                (item.x, item.y, item.w, item.h) = (0.0, 0.0, size[0], size[1]);
                continue;
            }
            item.scale(k, [0.0, 0.0]);
            item.x += dx;
            item.y += dy;
        }
        (self.size, self.pt) = (size, pt);
    }
}

pub fn recolor(slide: &mut Slide, old: &Look, new: &Look) {
    slide.colors(&mut |c| {
        if let Some(i) = old.colors.iter().position(|o| o == c) {
            *c = new.colors[i];
        }
    });
    for item in &mut slide.items {
        // Headings are the larger or bolder text when both fonts are the same.
        let size = item.text().and_then(|t| t.runs.first()).map(|r| (r.style.size, r.style.bold));
        item.fonts(&mut |f| {
            let heading = if old.heading == old.body { size.is_some_and(|s| s.0 >= 52.0) } else { *f == old.heading };
            if *f == old.heading || *f == old.body {
                *f = if heading { new.heading.clone() } else { new.body.clone() };
            }
        });
        item.fit();
    }
}

#[cfg(test)]
mod tests;
