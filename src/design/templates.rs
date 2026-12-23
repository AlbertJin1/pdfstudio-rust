//! Ready-made looks, slide layouts, designs and components.

use super::art::{self, Art};
use super::chart::{Chart, ChartKind, Series};
use super::text::{Align, List, Run, Style, Text, VAlign};
use super::*;

/// Colours (background, surface, text, quiet text, accent, second accent) and fonts that go together.
const LOOKS: &[(&str, [u32; 6], &str, &str)] = &[
    ("Indigo", [0xffffff, 0xf0f1fd, 0x1c1b3a, 0x66678a, 0x4f46e5, 0xf97362], "Segoe UI", "Segoe UI"),
    ("Midnight", [0x0d1226, 0x1a2140, 0xf5f7ff, 0x9aa5cc, 0x6d8bff, 0x35e0c2], "Segoe UI", "Segoe UI"),
    ("Paper", [0xfaf6ee, 0xefe7d8, 0x2b2620, 0x82776a, 0xb4532a, 0x3f6b5c], "Georgia", "Georgia"),
    ("Market", [0xfffdf5, 0xffedc2, 0x24160a, 0x7c6650, 0xe8470e, 0xf9b217], "Trebuchet MS", "Trebuchet MS"),
    ("Fresh", [0xf6fbf5, 0xdff1e0, 0x12321f, 0x5d7a68, 0x1f9d55, 0xf4a93a], "Segoe UI", "Segoe UI"),
    ("Mono", [0xfefefe, 0xededed, 0x101010, 0x707070, 0xe11d2e, 0x101113], "Arial", "Arial"),
    ("Ocean", [0xf4fbfe, 0xd8eff8, 0x0a2c3d, 0x557585, 0x0784b5, 0x0fb5a2], "Segoe UI", "Segoe UI"),
    ("Berry", [0xfffafc, 0xfce4ee, 0x3b1029, 0x8a6279, 0xc2256e, 0x7a3cc4], "Trebuchet MS", "Trebuchet MS"),
    ("Slate", [0x20262e, 0x2d3641, 0xf3f5f7, 0xa3b0bd, 0xffb454, 0x59c2ff], "Segoe UI", "Segoe UI"),
    ("Sunset", [0xfff7f2, 0xffe1d2, 0x3a1720, 0x8b636a, 0xf0523d, 0xa23bc0], "Georgia", "Segoe UI"),
    ("Forest", [0x10241c, 0x1b382c, 0xf1f7ee, 0x9db8a7, 0x8fd14f, 0xf2c14e], "Georgia", "Segoe UI"),
    ("Sky", [0xffffff, 0xe6f1ff, 0x10233f, 0x5f7391, 0x2b7fff, 0xffc02e], "Calibri", "Calibri"),
    ("Coffee", [0xf7f1ea, 0xe8dac9, 0x33231a, 0x836d5e, 0x7b4b2a, 0xc98b3c], "Times New Roman", "Arial"),
    ("Gold", [0x141210, 0x24201b, 0xf8f1e2, 0xb3a68d, 0xd9ae52, 0xf6dfa4], "Georgia", "Segoe UI"),
    ("Aurora", [0x0b0b1e, 0x1b1a3a, 0xf7f5ff, 0xa9a5d0, 0x8b5cf6, 0x22d3ee], "Segoe UI Semibold", "Segoe UI"),
    ("Maison", [0xf6f1ea, 0xe6dccf, 0x1f1a17, 0x857769, 0x9c6b4a, 0x2f3b35], "Palatino Linotype", "Corbel"),
    ("Atlas", [0xffffff, 0xebf3f1, 0x0c2a2a, 0x5b7573, 0x0f766e, 0xf59e0b], "Segoe UI Semibold", "Segoe UI"),
    ("Solstice", [0xfff8ef, 0xfde7cf, 0x2d1b33, 0x7f6a80, 0xe2552f, 0xf7b538], "Georgia", "Segoe UI"),
    ("Noir", [0x0e0e10, 0x1f1f24, 0xf4f2ee, 0x9b9892, 0xd4f24a, 0xff5c38], "Segoe UI Black", "Segoe UI"),
    ("Botanica", [0xf4f5ee, 0xe0e6d5, 0x24332a, 0x6f7f70, 0x5a7a57, 0xd08f6c], "Constantia", "Candara"),
    ("Neon", [0x0a0614, 0x1d1133, 0xfdf7ff, 0xb39ccf, 0xff2e93, 0x2de2e6], "Segoe UI Black", "Segoe UI"),
    ("Studio", [0xf4f1ea, 0xdedacf, 0x141414, 0x6e6a62, 0x1f3cff, 0xff4d1c], "Arial Black", "Arial"),
    ("Fiesta", [0xfff6e5, 0xffe2ae, 0x3a0d12, 0x85564a, 0xd7263d, 0x1b998b], "Franklin Gothic Medium", "Trebuchet MS"),
    ("Classroom", [0xfbfcff, 0xe3ecff, 0x1d2a56, 0x66739c, 0x3d6bff, 0xffb703], "Segoe Print", "Segoe UI"),
    ("Rosé", [0xfdf5f3, 0xf6dcd7, 0x43202b, 0x8f6670, 0xb85d6f, 0xb98b4e], "Palatino Linotype", "Candara"),
    ("Regent", [0x0f1b33, 0x1c2c4e, 0xf7f3e8, 0xa9b2c8, 0xd8b36a, 0x7fa6d9], "Constantia", "Corbel"),
    ("Blueprint", [0x0c3b70, 0x14508f, 0xf3f8ff, 0xa9c6e8, 0xffd23f, 0x6fd3ff], "Arial", "Arial"),
    ("Comic", [0xfffef8, 0xffe9a8, 0x15131a, 0x6b6470, 0xffcf1a, 0xf0323c], "Impact", "Comic Sans MS"),
    ("Postcard", [0xfbf5e9, 0xf0e2c8, 0x23364a, 0x7c8487, 0x1f7a8c, 0xe7795b], "Georgia", "Candara"),
    ("Memphis", [0xfff9f2, 0xffd9e3, 0x1b1530, 0x726a86, 0xff5a78, 0x35c9b5], "Arial Black", "Trebuchet MS"),
    ("Holiday", [0x0f3d3a, 0xa7d3c4, 0xfdf9ef, 0x8a6242, 0x2fa37c, 0xf6c453], "Georgia", "Candara"),
    ("Quiz", [0x1c0f4a, 0x3a1f8c, 0xffffff, 0xb9a9ee, 0xd94bd0, 0xffd43b], "Segoe UI Black", "Segoe UI"),
];

pub fn look_count() -> usize {
    LOOKS.len()
}

pub fn look_name(i: usize) -> &'static str {
    LOOKS[i].0
}

pub fn look(i: usize) -> Look {
    let (_, colors, heading, body) = LOOKS[i];
    let font = |name: &str| if matches!(name, "Arial" | "Times New Roman") || crate::fonts::system_named(name).is_some() { name } else { "Arial" }.to_string();
    Look { colors: colors.map(|c| [(c >> 16) as u8, (c >> 8) as u8, c as u8]), heading: font(heading), body: font(body) }
}

/// Sizes to start with: name, note, units, points per unit.
pub const SIZES: &[(&str, &str, P, f32)] = &[
    ("Presentation", "16:9 slides", [1920.0, 1080.0], 0.5),
    ("Presentation 4:3", "Older projectors", [1440.0, 1080.0], 0.5),
    ("A4 document", "Portrait", [1240.0, 1754.0], 0.48),
    ("A4 landscape", "Certificates, handouts", [1754.0, 1240.0], 0.48),
    ("Letter", "8.5 × 11 in", [1275.0, 1650.0], 0.48),
    ("Poster A3", "Portrait", [1754.0, 2480.0], 0.48),
    ("Square post", "1080 × 1080", [1080.0, 1080.0], 0.5),
    ("Portrait post", "1080 × 1350", [1080.0, 1350.0], 0.5),
    ("Story", "1080 × 1920", [1080.0, 1920.0], 0.5),
    ("Cover photo", "1640 × 624", [1640.0, 624.0], 0.5),
    ("Video thumbnail", "1280 × 720", [1280.0, 720.0], 0.5),
    ("Business card", "3.5 × 2 in", [1050.0, 600.0], 0.24),
    ("Banner", "Wide sign", [2400.0, 800.0], 0.5),
    ("A5 flyer", "Portrait", [874.0, 1240.0], 0.48),
    ("Slim flyer", "99 × 210 mm", [1169.0, 2480.0], 0.24),
    ("Postcard", "6 × 4 in", [1800.0, 1200.0], 0.24),
    ("Voucher", "7 × 3 in", [2100.0, 900.0], 0.24),
    ("Label", "3 × 2 in", [900.0, 600.0], 0.24),
    ("ID badge", "2.1 × 3.4 in", [638.0, 1012.0], 0.24),
    ("Bookmark", "2 × 6 in", [600.0, 1800.0], 0.24),
    ("Roll-up banner", "85 × 200 cm", [850.0, 2000.0], 2.8346),
    ("Infographic", "Long page", [1080.0, 2700.0], 0.5),
    ("Profile banner", "1584 × 396", [1584.0, 396.0], 0.5),
    ("Email header", "1200 × 400", [1200.0, 400.0], 0.5),
    ("Phone wallpaper", "1170 × 2532", [1170.0, 2532.0], 0.5),
    ("Logo", "1000 × 1000", [1000.0, 1000.0], 0.25),
];

pub(super) const BG: usize = 0;
pub(super) const SURFACE: usize = 1;
pub(super) const INK: usize = 2;
pub(super) const QUIET: usize = 3;
pub(super) const ACCENT: usize = 4;
pub(super) const SECOND: usize = 5;

/// Puts layers together in the colours of a look.
pub(super) struct Kit<'a> {
    pub look: &'a Look,
    pub items: Vec<Item>,
    pub assets: Assets,
    pub size: P,
    /// What is behind everything.
    pub back: Fill,
    pub picture: (String, f32),
    /// How a page of a presentation comes in.
    pub way: Transition,
}

/// Fonts whose letters are already as strong as they should be.
fn finished(font: &str) -> bool {
    ["Black", "Semibold", "Light", "Franklin", "Impact", "Palatino", "Constantia", "Gabriola", "Print", "Script", "Ink Free"].iter().any(|w| font.contains(w))
}

pub(super) fn light(c: Rgb) -> bool {
    0.299 * c[0] as f32 + 0.587 * c[1] as f32 + 0.114 * c[2] as f32 > 150.0
}

impl<'a> Kit<'a> {
    pub fn new(look: &'a Look) -> Self {
        Kit { look, items: Vec::new(), assets: Assets::new(), size: [W, H], back: Fill::Solid(look.colors[BG]), picture: (String::new(), 1.0), way: Transition::Fade }
    }

    pub fn c(&self, role: usize) -> Rgb {
        self.look.colors[role]
    }

    /// Text colour that can be read on a colour of the look.
    pub fn on(&self, role: usize) -> Rgb {
        let dark = if light(self.c(BG)) { self.c(INK) } else { self.c(BG) };
        let pale = if light(self.c(BG)) { self.c(BG) } else { self.c(INK) };
        if light(self.c(role)) { dark } else { pale }
    }

    pub fn push(&mut self, item: Item) -> &mut Item {
        self.items.push(item);
        self.items.last_mut().expect("just added")
    }

    pub fn style(&self, size: f32, color: Rgb, heading: bool) -> Style {
        Style { font: if heading { &self.look.heading } else { &self.look.body }.clone(), size, color, bold: heading && !finished(&self.look.heading), ..Default::default() }
    }

    pub fn words(&mut self, x: f32, y: f32, w: f32, text: &str, size: f32, color: Rgb, heading: bool) -> &mut Item {
        let style = self.style(size, color, heading);
        let text = Text { leading: if heading { 1.08 } else { 1.35 }, ..Text::plain(text, style) };
        let h = text.height(w);
        self.push(Item::new(x, y, w, h, Kind::Text(text)))
    }

    /// Words of the body font in a colour of the look.
    pub fn say(&mut self, x: f32, y: f32, w: f32, text: &str, size: f32, role: usize) -> &mut Item {
        let c = self.c(role);
        self.words(x, y, w, text, size, c, false)
    }

    /// The same in the heading font.
    pub fn head(&mut self, x: f32, y: f32, w: f32, text: &str, size: f32, role: usize) -> &mut Item {
        let c = self.c(role);
        self.words(x, y, w, text, size, c, true)
    }

    /// Small words with room between the letters.
    pub fn tag(&mut self, x: f32, y: f32, w: f32, text: &str, size: f32, role: usize) -> &mut Item {
        self.say(x, y, w, text, size, role).strong().spacing(160.0)
    }

    /// A painted picture.
    pub fn art(&mut self, b: [f32; 4], art: Art, mask: ShapeKind, radius: f32) -> &mut Item {
        let (name, asset) = art::asset(art::SAMPLE, art, &art::colors(self.look), b[2], b[3]);
        self.assets.entry(name.clone()).or_insert_with(|| Arc::new(asset));
        self.push(Item::new(b[0], b[1], b[2], b[3], Kind::Picture(Picture { asset: name, mask, radius, ..Default::default() })))
    }

    /// A painted picture behind the whole slide.
    pub fn backdrop(&mut self, art: Art, alpha: f32) {
        let (name, asset) = art::asset(art::CHOSEN, art, &art::colors(self.look), self.size[0], self.size[1]);
        self.assets.entry(name.clone()).or_insert_with(|| Arc::new(asset));
        self.picture = (name, alpha);
    }

    /// A pane that lets the background through.
    pub fn glass(&mut self, b: [f32; 4], radius: f32) -> &mut Item {
        let ink = self.c(INK);
        let item = self.shape(ShapeKind::Rect, b, Fill::Solid(ink), radius);
        item.opacity = 0.1;
        item
    }

    pub fn grad(&mut self, b: [f32; 4], from: usize, to: usize, angle: f32, radius: f32) -> &mut Item {
        let fill = Fill::Gradient { from: self.c(from), to: self.c(to), angle, radial: false };
        self.shape(ShapeKind::Rect, b, fill, radius)
    }

    /// Only the edge of a shape.
    pub fn ring(&mut self, kind: ShapeKind, b: [f32; 4], width: f32, role: usize, radius: f32) -> &mut Item {
        let color = self.c(role);
        self.push(Item::new(b[0], b[1], b[2], b[3], Kind::Shape(Shape { kind, radius, border: Border { width, color, dash: Dash::Solid }, ..Default::default() })))
    }

    pub fn line(&mut self, a: P, b: P, width: f32, role: usize) -> &mut Item {
        let c = self.c(role);
        self.rule(a, b, width, c)
    }

    pub fn code(&mut self, x: f32, y: f32, size: f32, text: &str, role: usize, round: bool) -> &mut Item {
        let fill = Fill::Solid(self.c(role));
        let path = super::qr::encode(text).map(|c| c.path(round)).unwrap_or_default();
        self.push(Item::new(x, y, size, size, Kind::Shape(Shape { path, code: text.into(), fill, radius: if round { 1.0 } else { 0.0 }, ..Default::default() })))
    }

    pub fn title(&mut self, x: f32, y: f32, w: f32, text: &str, size: f32) -> &mut Item {
        let c = self.c(INK);
        self.words(x, y, w, text, size, c, true)
    }

    pub fn body(&mut self, x: f32, y: f32, w: f32, text: &str, size: f32) -> &mut Item {
        let c = self.c(QUIET);
        self.words(x, y, w, text, size, c, false)
    }

    pub fn shape(&mut self, kind: ShapeKind, b: [f32; 4], fill: Fill, radius: f32) -> &mut Item {
        self.push(Item::new(b[0], b[1], b[2], b[3], Kind::Shape(Shape { kind, fill, radius, ..Default::default() })))
    }

    pub fn block(&mut self, b: [f32; 4], role: usize, radius: f32) -> &mut Item {
        let fill = Fill::Solid(self.c(role));
        self.shape(ShapeKind::Rect, b, fill, radius)
    }

    /// A shape with words in it.
    pub fn label(&mut self, kind: ShapeKind, b: [f32; 4], role: usize, radius: f32, text: &str, size: f32) -> &mut Item {
        let mut style = self.style(size, self.on(role), true);
        style.font = self.look.body.clone();
        style.bold = true;
        let fill = Fill::Solid(self.c(role));
        let text = Text { align: Align::Center, valign: VAlign::Middle, pad: size * 0.2, leading: 1.15, ..Text::plain(text, style) };
        self.push(Item::new(b[0], b[1], b[2], b[3], Kind::Shape(Shape { kind, fill, radius, text, ..Default::default() })))
    }

    pub fn frame(&mut self, b: [f32; 4], mask: ShapeKind, radius: f32) -> &mut Item {
        self.push(Item::new(b[0], b[1], b[2], b[3], Kind::Picture(Picture { mask, radius, ..Default::default() })))
    }

    pub fn icon(&mut self, x: f32, y: f32, size: f32, name: &str, color: Rgb) -> &mut Item {
        self.push(Item::new(x, y, size, size, Kind::Icon(IconArt { name: name.into(), color, weight: 2.0 })))
    }

    pub fn rule(&mut self, a: P, b: P, width: f32, color: Rgb) -> &mut Item {
        self.push(super::pptx_in::line_between(a, b, Line { stroke: Border { width, color, dash: Dash::Solid }, ..Default::default() }))
    }

    /// A line between two things.
    pub fn link(&mut self, a: P, b: P, width: f32, role: usize, way: Way, end: Tip) -> &mut Item {
        let color = self.c(role);
        self.push(super::pptx_in::line_between(a, b, Line { stroke: Border { width, color, dash: Dash::Solid }, way, end, ..Default::default() }))
    }

    pub fn chart(&mut self, b: [f32; 4], kind: ChartKind, labels: &[&str], series: &[(&str, &[f32])], size: f32) -> &mut Item {
        let colors = vec![self.c(ACCENT), self.c(SECOND), self.c(QUIET), self.c(INK)];
        let chart = Chart {
            kind,
            labels: labels.iter().map(|l| l.to_string()).collect(),
            series: series.iter().map(|s| Series { name: s.0.into(), values: s.1.to_vec() }).collect(),
            colors,
            ink: self.c(INK),
            font: self.look.body.clone(),
            size,
            legend: series.len() > 1 || matches!(kind, ChartKind::Pie | ChartKind::Donut | ChartKind::HalfDonut),
            ..Default::default()
        };
        self.push(Item::new(b[0], b[1], b[2], b[3], Kind::Chart(chart)))
    }

    pub fn table(&mut self, b: [f32; 4], rows: &[&[&str]], size: f32) -> &mut Item {
        let table = Table {
            rows: rows.iter().map(|r| r.iter().map(|c| c.to_string()).collect()).collect(),
            columns: vec![1.0; rows[0].len()],
            style: self.style(size, self.c(INK), false),
            align: Align::Left,
            header: true,
            header_fill: self.c(ACCENT),
            header_ink: self.on(ACCENT),
            fill: self.c(BG),
            band: self.c(SURFACE),
            lines: self.c(SURFACE),
            line_width: size * 0.06,
        };
        let mut item = Item::new(b[0], b[1], b[2], b[3], Kind::Table(table));
        item.fit();
        self.push(item)
    }
}

pub(super) trait Tune {
    fn align(&mut self, a: Align) -> &mut Self;
    fn list(&mut self, l: List) -> &mut Self;
    fn spacing(&mut self, v: f32) -> &mut Self;
    fn faded(&mut self, v: f32) -> &mut Self;
    fn turned(&mut self, v: f32) -> &mut Self;
    fn shade(&mut self, blur: f32, y: f32, alpha: f32) -> &mut Self;
    fn enters(&mut self, e: Entrance) -> &mut Self;
    fn mid(&mut self) -> &mut Self;
    fn right(&mut self) -> &mut Self;
    fn strong(&mut self) -> &mut Self;
    fn slanted(&mut self) -> &mut Self;
    fn font(&mut self, name: &str) -> &mut Self;
    fn leading(&mut self, v: f32) -> &mut Self;
    fn effect(&mut self, e: Effect) -> &mut Self;
    fn bent(&mut self, v: f32) -> &mut Self;
    fn struck(&mut self) -> &mut Self;
    /// Makes the letters smaller until the text is no higher than this.
    fn within(&mut self, h: f32) -> &mut Self;
}

fn restyled(item: &mut Item, f: impl Fn(&mut Style)) -> &mut Item {
    if let Some(t) = item.text_mut() {
        t.restyle(f);
    }
    item.fit();
    item
}

impl Tune for Item {
    fn align(&mut self, a: Align) -> &mut Self {
        if let Some(t) = self.text_mut() {
            t.align = a;
        }
        self
    }
    fn list(&mut self, l: List) -> &mut Self {
        if let Some(t) = self.text_mut() {
            t.list = l;
            t.gap = t.style().size * 0.45;
        }
        self.fit();
        self
    }
    fn spacing(&mut self, v: f32) -> &mut Self {
        if let Some(t) = self.text_mut() {
            t.spacing = v;
        }
        self.fit();
        self
    }
    fn faded(&mut self, v: f32) -> &mut Self {
        self.opacity = v;
        self
    }
    fn turned(&mut self, v: f32) -> &mut Self {
        self.angle = v;
        self
    }
    fn shade(&mut self, blur: f32, y: f32, alpha: f32) -> &mut Self {
        self.shadow = Some(Shadow { x: 0.0, y, blur, color: [0; 3], alpha });
        self
    }
    fn enters(&mut self, e: Entrance) -> &mut Self {
        self.entrance = e;
        self
    }
    fn mid(&mut self) -> &mut Self {
        self.align(Align::Center)
    }
    fn right(&mut self) -> &mut Self {
        self.align(Align::Right)
    }
    fn strong(&mut self) -> &mut Self {
        restyled(self, |s| s.bold = true)
    }
    fn slanted(&mut self) -> &mut Self {
        restyled(self, |s| s.italic = true)
    }
    fn font(&mut self, name: &str) -> &mut Self {
        let known = crate::fonts::system_named(name).is_some();
        restyled(self, |s| {
            if known {
                s.font = name.into();
                s.bold &= !finished(name);
            }
        })
    }
    fn leading(&mut self, v: f32) -> &mut Self {
        if let Some(t) = self.text_mut() {
            t.leading = v;
        }
        self.fit();
        self
    }
    fn effect(&mut self, e: Effect) -> &mut Self {
        if let Some(t) = self.text_mut() {
            t.effect = e;
        }
        self
    }
    fn bent(&mut self, v: f32) -> &mut Self {
        if let Some(t) = self.text_mut() {
            t.curve = v;
        }
        self.fit();
        self
    }
    fn struck(&mut self) -> &mut Self {
        restyled(self, |s| s.strike = true)
    }
    fn within(&mut self, h: f32) -> &mut Self {
        for _ in 0..40 {
            if self.h <= h {
                break;
            }
            restyled(self, |s| s.size *= 0.96);
        }
        self
    }
}

// -------------------------------------------------------------------------------------------------------
// Slide layouts

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layout {
    Title,
    Agenda,
    Section,
    Bullets,
    Columns,
    PictureText,
    Gallery,
    Numbers,
    Chart,
    Share,
    Table,
    Quote,
    Process,
    Timeline,
    Team,
    Closing,
    Blank,
}

impl Layout {
    pub const ALL: [(Layout, &'static str); 17] = [
        (Layout::Title, "Title"),
        (Layout::Agenda, "Agenda"),
        (Layout::Section, "Section"),
        (Layout::Bullets, "Title and list"),
        (Layout::Columns, "Two columns"),
        (Layout::PictureText, "Picture and text"),
        (Layout::Gallery, "Three pictures"),
        (Layout::Numbers, "Key numbers"),
        (Layout::Chart, "Chart"),
        (Layout::Share, "Shares"),
        (Layout::Table, "Table"),
        (Layout::Quote, "Quote"),
        (Layout::Process, "Process"),
        (Layout::Timeline, "Timeline"),
        (Layout::Team, "Team"),
        (Layout::Closing, "Closing"),
        (Layout::Blank, "Blank"),
    ];
}

/// How a presentation is decorated.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decor {
    Soft,
    Night,
    Print,
    Market,
    Garden,
    Swiss,
}

/// Decoration that suits a look.
pub fn decor_for(look: &Look) -> Decor {
    let all = [Decor::Soft, Decor::Night, Decor::Print, Decor::Market, Decor::Garden, Decor::Swiss];
    let known = (0..all.len()).find(|i| self::look(*i).colors == look.colors);
    known.map(|i| all[i]).unwrap_or(if light(look.colors[BG]) { Decor::Soft } else { Decor::Night })
}

const W: f32 = 1920.0;
const H: f32 = 1080.0;

/// Decoration behind the content. `strong` is for title and section slides.
fn decorate(k: &mut Kit, decor: Decor, strong: bool) {
    let (accent, second, surface) = (k.c(ACCENT), k.c(SECOND), k.c(SURFACE));
    let grad = |from, to, angle| Fill::Gradient { from, to, angle, radial: false };
    match decor {
        Decor::Soft => {
            if strong {
                k.shape(ShapeKind::Blob, [1130.0, -260.0, 1080.0, 1080.0], grad(accent, second, 60.0), 0.0).turned(18.0);
                k.shape(ShapeKind::Ellipse, [1010.0, 730.0, 300.0, 300.0], Fill::Solid(surface), 0.0);
                k.shape(ShapeKind::Ring, [1640.0, 720.0, 230.0, 230.0], Fill::Solid(second), 0.0).faded(0.35);
            } else {
                k.shape(ShapeKind::Blob, [1650.0, -170.0, 430.0, 430.0], grad(accent, second, 60.0), 0.0);
                k.block([0.0, 1050.0, W, 30.0], SURFACE, 0.0);
            }
        }
        Decor::Night => {
            if strong {
                k.shape(ShapeKind::Ellipse, [1050.0, -380.0, 1250.0, 1250.0], Fill::Gradient { from: accent, to: k.c(BG), angle: 0.0, radial: true }, 0.0).faded(0.75);
                k.shape(ShapeKind::Ellipse, [-420.0, 620.0, 900.0, 900.0], Fill::Gradient { from: second, to: k.c(BG), angle: 0.0, radial: true }, 0.0).faded(0.35);
                for (i, r) in [560.0f32, 420.0, 280.0].into_iter().enumerate() {
                    let item = k.shape(ShapeKind::Ellipse, [1500.0 - r / 2.0 + i as f32 * 20.0, 540.0 - r / 2.0, r, r], Fill::None, 0.0);
                    if let Kind::Shape(s) = &mut item.kind {
                        s.border = Border { width: 3.0, color: if i == 1 { second } else { accent }, dash: if i == 1 { Dash::Dashed } else { Dash::Solid } };
                    }
                }
            } else {
                k.shape(ShapeKind::Rect, [0.0, 0.0, W, 10.0], grad(accent, second, 0.0), 0.0);
                k.shape(ShapeKind::Ellipse, [1500.0, -420.0, 800.0, 800.0], Fill::Gradient { from: accent, to: k.c(BG), angle: 0.0, radial: true }, 0.0).faded(0.35);
            }
        }
        Decor::Print => {
            let ink = k.c(INK);
            if strong {
                k.block([1240.0, 0.0, 680.0, H], SURFACE, 0.0);
                k.shape(ShapeKind::Arch, [1360.0, 190.0, 440.0, 890.0], Fill::Solid(accent), 0.0);
                k.shape(ShapeKind::Ellipse, [1450.0, 300.0, 260.0, 260.0], Fill::Solid(k.c(BG)), 0.0);
            } else {
                k.rule([120.0, 990.0], [1800.0, 990.0], 2.0, ink);
            }
            k.rule([120.0, 90.0], [if strong { 1120.0 } else { 1800.0 }, 90.0], 2.0, ink);
        }
        Decor::Market => {
            if strong {
                k.shape(ShapeKind::Parallelogram, [1080.0, 0.0, 1100.0, H], Fill::Solid(second), 0.0);
                k.shape(ShapeKind::Parallelogram, [1300.0, 0.0, 1100.0, H], Fill::Solid(accent), 0.0);
                k.shape(ShapeKind::Burst, [1210.0, 330.0, 420.0, 420.0], Fill::Solid(k.c(BG)), 0.0).turned(-8.0);
            } else {
                k.block([0.0, 0.0, 44.0, H], ACCENT, 0.0);
                k.block([44.0, 0.0, 14.0, H], SECOND, 0.0);
            }
        }
        Decor::Garden => {
            if strong {
                k.block([0.0, 0.0, W, H], SURFACE, 0.0);
                k.block([70.0, 70.0, W - 140.0, H - 140.0], BG, 48.0);
                k.shape(ShapeKind::Leaf, [1290.0, 180.0, 420.0, 420.0], Fill::Solid(accent), 0.0);
                k.shape(ShapeKind::Leaf, [1480.0, 520.0, 320.0, 320.0], Fill::Solid(second), 0.0).turned(90.0);
                k.shape(ShapeKind::Leaf, [1190.0, 620.0, 220.0, 220.0], Fill::Solid(surface), 0.0).turned(90.0);
            } else {
                k.shape(ShapeKind::Leaf, [1690.0, 60.0, 130.0, 130.0], Fill::Solid(accent), 0.0);
                k.shape(ShapeKind::Leaf, [1600.0, 110.0, 80.0, 80.0], Fill::Solid(second), 0.0).turned(90.0);
            }
        }
        Decor::Swiss => {
            if strong {
                k.block([1280.0, 0.0, 640.0, H], ACCENT, 0.0);
                k.shape(ShapeKind::Ellipse, [1060.0, 420.0, 440.0, 440.0], Fill::Solid(k.c(INK)), 0.0);
            } else {
                k.block([120.0, 96.0, 90.0, 14.0], ACCENT, 0.0);
            }
        }
    }
}

/// One slide of 1920 × 1080 units.
pub fn slide(layout: Layout, look: &Look, decor: Decor) -> Slide {
    let mut k = Kit::new(look);
    let (accent, ink, quiet) = (k.c(ACCENT), k.c(INK), k.c(QUIET));
    let x = 120.0;
    if layout != Layout::Blank {
        decorate(&mut k, decor, matches!(layout, Layout::Title | Layout::Section | Layout::Closing));
    }
    let head = |k: &mut Kit, text: &str| {
        k.title(x, 128.0, 1400.0, text, 68.0).enters(Entrance::Fade).name = "Title".into();
    };
    match layout {
        Layout::Blank => {}
        Layout::Title => {
            k.words(x, 290.0, 900.0, "PRESENTATION  ·  2026", 26.0, accent, false).spacing(160.0);
            k.title(x, 350.0, 960.0, "Your big idea starts here", 116.0).enters(Entrance::Rise).name = "Title".into();
            k.body(x, 640.0, 820.0, "Add a short line that tells people what this presentation is about.", 36.0).enters(Entrance::Fade);
            k.label(ShapeKind::Rect, [x, 800.0, 300.0, 78.0], ACCENT, 39.0, "Your name", 28.0).enters(Entrance::Fade);
        }
        Layout::Section => {
            k.words(x, 300.0, 500.0, "01", 190.0, accent, true).enters(Entrance::Rise);
            k.title(x, 540.0, 1000.0, "Section title", 104.0).enters(Entrance::Rise).name = "Title".into();
            k.body(x, 680.0, 820.0, "One sentence about what comes next.", 36.0);
        }
        Layout::Closing => {
            k.title(x, 330.0, 940.0, "Thank you", 150.0).enters(Entrance::Rise).name = "Title".into();
            k.body(x, 530.0, 820.0, "Questions? Get in touch.", 40.0);
            for (i, (icon, text)) in [("Mail", "name@company.com"), ("Phone", "+63 900 000 0000"), ("Globe", "www.company.com")].into_iter().enumerate() {
                let y = 660.0 + i as f32 * 76.0;
                k.icon(x, y, 44.0, icon, accent);
                k.words(x + 72.0, y - 2.0, 760.0, text, 32.0, ink, false);
            }
        }
        Layout::Agenda => {
            head(&mut k, "Agenda");
            for (i, (name, note)) in [("Where we stand", "Results of the last period"), ("What we learned", "Customers, stores and team"), ("What comes next", "Goals and dates"), ("What we need", "Budget and people")].into_iter().enumerate() {
                let y = 310.0 + i as f32 * 160.0;
                k.label(ShapeKind::Rect, [x, y, 104.0, 104.0], if i == 0 { ACCENT } else { SURFACE }, 28.0, &format!("{}", i + 1), 44.0);
                k.words(x + 150.0, y + 2.0, 1200.0, name, 42.0, ink, true);
                k.body(x + 150.0, y + 56.0, 1200.0, note, 28.0);
            }
        }
        Layout::Bullets => {
            head(&mut k, "Say it in a few points");
            k.words(x, 310.0, 1500.0, "Start with the point that matters most\nKeep each line short enough to read at a glance\nUse numbers where you have them\nEnd with what should happen next", 42.0, ink, false).list(List::Bullets).enters(Entrance::Rise);
        }
        Layout::Columns => {
            head(&mut k, "Compare two things");
            for (i, (name, text)) in [("Before", "Orders written by hand\nStock counted once a month\nReports ready after a week"), ("After", "Orders entered once\nStock always up to date\nReports ready the same day")].into_iter().enumerate() {
                let left = x + i as f32 * 860.0;
                k.block([left, 310.0, 820.0, 600.0], SURFACE, 36.0);
                k.block([left + 56.0, 372.0, 70.0, 12.0], if i == 0 { QUIET } else { ACCENT }, 6.0);
                k.title(left + 56.0, 410.0, 700.0, name, 52.0);
                k.words(left + 56.0, 510.0, 700.0, text, 36.0, ink, false).list(List::Bullets);
            }
        }
        Layout::PictureText => {
            k.frame([x, 150.0, 780.0, 780.0], ShapeKind::Rect, 40.0).enters(Entrance::Pan);
            k.title(1000.0, 260.0, 780.0, "A picture says it best", 72.0).enters(Entrance::Rise).name = "Title".into();
            k.body(1000.0, 460.0, 780.0, "Drag a photo from the Pictures panel onto the frame. It is cropped to fit, and you can adjust it at any time.", 34.0);
            k.label(ShapeKind::Rect, [1000.0, 740.0, 280.0, 74.0], ACCENT, 37.0, "Learn more", 28.0);
        }
        Layout::Gallery => {
            head(&mut k, "Three moments");
            for (i, name) in ["First picture", "Second picture", "Third picture"].into_iter().enumerate() {
                let left = x + i as f32 * 573.0;
                k.frame([left, 310.0, 533.0, 480.0], ShapeKind::Rect, 32.0).enters(Entrance::Rise);
                k.words(left, 820.0, 533.0, name, 36.0, ink, true);
                k.body(left, 870.0, 533.0, "A short caption", 28.0);
            }
        }
        Layout::Numbers => {
            head(&mut k, "The numbers that matter");
            for (i, (n, name, icon)) in [("128", "Stores online", "Store"), ("94%", "Orders on time", "Truck"), ("₱2.4M", "Sales this month", "Growth")].into_iter().enumerate() {
                let left = x + i as f32 * 573.0;
                let role = if i == 0 { ACCENT } else { SURFACE };
                let color = if i == 0 { k.on(ACCENT) } else { ink };
                k.block([left, 330.0, 533.0, 520.0], role, 40.0).enters(Entrance::Rise);
                k.icon(left + 50.0, 384.0, 78.0, icon, if i == 0 { color } else { accent });
                k.words(left + 50.0, 540.0, 440.0, n, 118.0, color, true);
                k.words(left + 50.0, 700.0, 440.0, name, 34.0, if i == 0 { color } else { quiet }, false);
            }
        }
        Layout::Chart => {
            head(&mut k, "Sales by quarter");
            k.chart([x, 290.0, 1140.0, 680.0], ChartKind::Columns, &["Q1", "Q2", "Q3", "Q4"], &[("This year", &[42.0, 55.0, 61.0, 78.0]), ("Last year", &[38.0, 41.0, 52.0, 57.0])], 28.0);
            k.block([1340.0, 320.0, 460.0, 560.0], SURFACE, 36.0);
            k.words(1390.0, 370.0, 370.0, "+37%", 100.0, accent, true);
            k.words(1390.0, 500.0, 370.0, "in the last quarter", 34.0, ink, true);
            k.body(1390.0, 570.0, 370.0, "Say in one or two sentences why the number changed.", 30.0);
        }
        Layout::Share => {
            head(&mut k, "Where sales come from");
            k.chart([x, 290.0, 860.0, 690.0], ChartKind::Donut, &["In store", "Delivery", "Online", "Partners"], &[("Share", &[52.0, 24.0, 16.0, 8.0])], 30.0);
            k.words(1080.0, 380.0, 720.0, "More than half is still sold in store", 56.0, ink, true);
            k.body(1080.0, 560.0, 700.0, "Double-click the chart or use the Edit panel to put in your own numbers. The shares are worked out for you.", 32.0);
        }
        Layout::Table => {
            head(&mut k, "Compare in a table");
            let rows: &[&[&str]] = &[&["Branch", "Target", "Sales", "Status"], &["Cagayan de Oro", "₱800,000", "₱842,500", "Reached"], &["Iligan", "₱500,000", "₱476,200", "Close"], &["Butuan", "₱450,000", "₱491,000", "Reached"], &["Davao", "₱900,000", "₱934,800", "Reached"]];
            k.table([x, 310.0, 1680.0, 600.0], rows, 34.0);
        }
        Layout::Quote => {
            k.words(x, 170.0, 400.0, "“", 380.0, accent, true);
            k.title(x + 60.0, 390.0, 1500.0, "A strong sentence that people will remember after the meeting.", 84.0).enters(Entrance::Fade);
            k.rule([x + 60.0, 730.0], [x + 180.0, 730.0], 6.0, accent);
            k.words(x + 60.0, 765.0, 900.0, "Name of the person", 38.0, ink, true);
            k.body(x + 60.0, 818.0, 900.0, "Role, company", 30.0);
        }
        Layout::Process => {
            head(&mut k, "How it works");
            let steps = [("Plan", "Agree on the goal", "Target"), ("Prepare", "Collect what you need", "Box"), ("Do", "Work step by step", "Lightning"), ("Review", "Learn and improve", "Bar chart")];
            for (i, (name, text, icon)) in steps.into_iter().enumerate() {
                let left = x + i as f32 * 420.0;
                k.label(ShapeKind::Step, [left, 330.0, 440.0, 130.0], if i % 2 == 0 { ACCENT } else { SECOND }, 0.0, name, 38.0).enters(Entrance::Pan);
                k.icon(left + 40.0, 530.0, 84.0, icon, accent);
                k.words(left + 40.0, 640.0, 340.0, text, 34.0, ink, true);
                k.body(left + 40.0, 740.0, 330.0, "Describe this step in a sentence.", 28.0);
            }
        }
        Layout::Timeline => {
            head(&mut k, "The road ahead");
            k.rule([x, 560.0], [1800.0, 560.0], 8.0, k.look.colors[SURFACE]);
            for (i, (date, name)) in [("January", "Kick-off"), ("March", "First stores"), ("June", "All regions"), ("October", "Review")].into_iter().enumerate() {
                let left = x + i as f32 * 440.0;
                k.shape(ShapeKind::Ellipse, [left, 538.0, 44.0, 44.0], Fill::Solid(if i == 0 { accent } else { k.look.colors[SECOND] }), 0.0).enters(Entrance::Pop);
                k.words(left, 450.0, 380.0, date, 36.0, accent, true);
                k.words(left, 620.0, 380.0, name, 40.0, ink, true);
                k.body(left, 680.0, 360.0, "What will be ready by then.", 28.0);
            }
        }
        Layout::Team => {
            head(&mut k, "The team");
            for i in 0..4 {
                let left = x + i as f32 * 430.0;
                k.frame([left + 25.0, 330.0, 340.0, 340.0], ShapeKind::Ellipse, 0.0).enters(Entrance::Pop);
                k.words(left, 710.0, 390.0, "First Last", 38.0, ink, true).align(Align::Center);
                k.body(left, 766.0, 390.0, "What they do", 28.0).align(Align::Center);
            }
        }
    }
    Slide { fill: Fill::Solid(look.colors[BG]), items: k.items, transition: Transition::Fade, ..Default::default() }
}

/// A slide layout fitted to the size of a design.
pub fn slide_for(layout: Layout, design: &Design) -> Slide {
    let mut one = Design { slides: vec![slide(layout, &design.look, decor_for(&design.look))], look: design.look.clone(), ..Default::default() };
    if one.size != design.size {
        one.resize(design.size, design.pt);
    }
    one.slides.remove(0)
}

// -------------------------------------------------------------------------------------------------------
// Whole designs

pub struct Template {
    pub name: &'static str,
    pub group: &'static str,
    /// Other words it is found by.
    pub words: &'static str,
    pub(super) source: Source,
}

pub(super) enum Source {
    Plain(fn() -> Design),
    /// Look, size and what draws each page.
    Pages(usize, usize, &'static [fn(&mut Kit)]),
}

fn deck(name: &str, i: usize, decor: Decor, layouts: &[(Layout, &str)]) -> Design {
    let look = look(i);
    let slides = layouts
        .iter()
        .map(|(l, title)| {
            let mut s = slide(*l, &look, decor);
            if let Some(item) = s.items.iter_mut().find(|i| i.name == "Title").filter(|_| !title.is_empty()) {
                if let Some(t) = item.text_mut() {
                    t.runs[0].text = title.to_string();
                }
                item.fit();
            }
            s
        })
        .collect();
    Design { name: name.into(), look, slides, ..Default::default() }
}

fn single(name: &str, look_index: usize, size: usize, fill: impl Fn(&Look) -> Fill, draw: impl Fn(&mut Kit, P)) -> Design {
    let look = look(look_index);
    let (_, _, size, pt) = SIZES[size];
    let mut kit = Kit::new(&look);
    draw(&mut kit, size);
    let items = kit.items;
    Design { name: name.into(), size, pt, slides: vec![Slide { fill: fill(&look), items, ..Default::default() }], look, ..Default::default() }
}

fn sale_post() -> Design {
    single("Sale post", 3, 6, |l| Fill::Gradient { from: l.colors[ACCENT], to: l.colors[SECOND], angle: 55.0, radial: false }, |k, _| {
        let bg = k.c(BG);
        k.shape(ShapeKind::Burst, [180.0, 210.0, 720.0, 720.0], Fill::Solid(bg), 0.0).shade(40.0, 16.0, 0.25).turned(-6.0);
        k.words(90.0, 80.0, 900.0, "THIS WEEKEND ONLY", 44.0, bg, true).align(Align::Center).spacing(120.0);
        let ink = k.c(INK);
        let accent = k.c(ACCENT);
        k.words(190.0, 390.0, 700.0, "UP TO", 52.0, ink, true).align(Align::Center);
        k.words(140.0, 430.0, 800.0, "50%", 250.0, accent, true).align(Align::Center);
        k.words(190.0, 690.0, 700.0, "OFF", 80.0, ink, true).align(Align::Center).spacing(200.0);
        k.label(ShapeKind::Rect, [240.0, 950.0, 600.0, 78.0], INK, 39.0, "In all stores · Sat and Sun", 32.0);
    })
}

fn story() -> Design {
    single("New arrival story", 7, 8, |l| Fill::Solid(l.colors[SURFACE]), |k, _| {
        let (accent, second, ink) = (k.c(ACCENT), k.c(SECOND), k.c(INK));
        k.shape(ShapeKind::Blob, [-200.0, 210.0, 1480.0, 1120.0], Fill::Gradient { from: accent, to: second, angle: 70.0, radial: false }, 0.0);
        k.frame([190.0, 400.0, 700.0, 900.0], ShapeKind::Arch, 0.0).shade(50.0, 24.0, 0.3);
        k.words(90.0, 120.0, 900.0, "NEW IN", 58.0, accent, true).align(Align::Center).spacing(300.0);
        k.title(90.0, 1390.0, 900.0, "Name of the product", 88.0).align(Align::Center);
        k.words(140.0, 1610.0, 800.0, "Tell people why they will love it.", 40.0, ink, false).align(Align::Center);
        k.label(ShapeKind::Rect, [320.0, 1730.0, 440.0, 96.0], ACCENT, 48.0, "Order now", 40.0);
    })
}

fn flyer() -> Design {
    single("Store flyer", 4, 2, |l| Fill::Solid(l.colors[BG]), |k, [w, h]| {
        let (bg, ink) = (k.c(BG), k.c(INK));
        k.block([0.0, 0.0, w, 620.0], ACCENT, 0.0);
        let green = k.c(ACCENT);
        k.shape(ShapeKind::Wave, [0.0, 540.0, w, 150.0], Fill::Solid(bg), 0.0);
        k.words(90.0, 90.0, 800.0, "GRAND OPENING", 40.0, bg, true).spacing(180.0);
        k.words(90.0, 160.0, 760.0, "A new store near you", 118.0, bg, true);
        k.shape(ShapeKind::Leaf, [900.0, 110.0, 250.0, 250.0], Fill::Solid(k.look.colors[SECOND]), 0.0);
        k.words(900.0, 170.0, 250.0, "FREE\ngift", 58.0, ink, true).align(Align::Center);
        for (i, (icon, name, text)) in [("Calendar", "Saturday, March 7", "Doors open at 9 am"), ("Location", "Main Street 12", "Next to the city market"), ("Gift", "First 100 customers", "Get a free shopping bag")].into_iter().enumerate() {
            let y = 780.0 + i as f32 * 190.0;
            k.block([90.0, y, 130.0, 130.0], SURFACE, 34.0);
            k.icon(123.0, y + 33.0, 64.0, icon, green);
            k.words(265.0, y + 14.0, 800.0, name, 46.0, ink, true);
            k.body(265.0, y + 74.0, 800.0, text, 32.0);
        }
        k.block([0.0, h - 330.0, w, 330.0], INK, 0.0);
        k.words(90.0, h - 262.0, 700.0, "See you there!", 72.0, bg, true);
        k.words(90.0, h - 160.0, 700.0, "www.yourstore.com  ·  +63 900 000 0000", 30.0, bg, false);
        k.label(ShapeKind::Rect, [830.0, h - 230.0, 320.0, 100.0], SECOND, 50.0, "Save the date", 34.0);
    })
}

fn certificate() -> Design {
    single("Certificate", 13, 3, |l| Fill::Solid(l.colors[BG]), |k, [w, h]| {
        let gold = k.c(ACCENT);
        for (m, t) in [(48.0, 6.0), (68.0, 2.0)] {
            let item = k.shape(ShapeKind::Rect, [m, m, w - 2.0 * m, h - 2.0 * m], Fill::None, 0.0);
            if let Kind::Shape(s) = &mut item.kind {
                s.border = Border { width: t, color: gold, dash: Dash::Solid };
            }
        }
        let ink = k.c(INK);
        k.words(150.0, 170.0, w - 300.0, "CERTIFICATE", 118.0, gold, true).align(Align::Center).spacing(160.0);
        k.words(150.0, 320.0, w - 300.0, "OF ACHIEVEMENT", 38.0, ink, false).align(Align::Center).spacing(360.0);
        k.body(150.0, 460.0, w - 300.0, "This certificate is proudly presented to", 34.0).align(Align::Center);
        k.words(150.0, 530.0, w - 300.0, "Name of the person", 104.0, ink, true).align(Align::Center);
        k.rule([w / 2.0 - 380.0, 676.0], [w / 2.0 + 380.0, 676.0], 2.0, gold);
        k.body(320.0, 712.0, w - 640.0, "for outstanding work and dedication throughout the year.", 34.0).align(Align::Center);
        k.icon(w / 2.0 - 70.0, 870.0, 140.0, "Award", gold);
        for (x, text) in [(230.0, "Date"), (w - 610.0, "Signature")] {
            k.rule([x, 990.0], [x + 380.0, 990.0], 2.0, k.look.colors[QUIET]);
            k.body(x, 1006.0, 380.0, text, 28.0).align(Align::Center);
        }
    })
}

fn price_card() -> Design {
    single("Price sign", 5, 3, |l| Fill::Solid(l.colors[BG]), |k, [w, h]| {
        let (ink, bg) = (k.c(INK), k.c(BG));
        k.block([0.0, 0.0, w, 220.0], ACCENT, 0.0);
        k.words(80.0, 62.0, w - 160.0, "SPECIAL PRICE", 88.0, bg, true).align(Align::Center).spacing(140.0);
        k.words(100.0, 290.0, 900.0, "Product name", 96.0, ink, true);
        k.body(100.0, 420.0, 860.0, "Brand, size or weight. Add a second line if you need it.", 38.0);
        k.words(100.0, 590.0, 940.0, "₱199", 330.0, k.look.colors[ACCENT], true);
        k.words(108.0, 980.0, 600.0, "Before ₱249", 54.0, k.look.colors[QUIET], false).text_mut().expect("text").restyle(|s| s.strike = true);
        k.frame([1060.0, 290.0, 600.0, 640.0], ShapeKind::Rect, 32.0);
        k.label(ShapeKind::Burst, [1420.0, 760.0, 300.0, 300.0], SECOND, 0.0, "SAVE\n₱50", 50.0).turned(8.0);
        k.body(100.0, h - 90.0, w - 200.0, "Valid while stocks last.", 26.0);
    })
}

fn invitation() -> Design {
    single("Invitation", 9, 7, |l| Fill::Solid(l.colors[BG]), |k, [w, h]| {
        let (accent, second, surface) = (k.c(ACCENT), k.c(SECOND), k.c(SURFACE));
        k.shape(ShapeKind::Arch, [90.0, 90.0, w - 180.0, h - 180.0], Fill::Solid(surface), 0.0);
        for (x, y, s, c) in [(40.0, 60.0, 190.0, accent), (170.0, 20.0, 130.0, second), (w - 230.0, 60.0, 190.0, second), (w - 300.0, 20.0, 130.0, accent)] {
            k.shape(ShapeKind::Leaf, [x, y, s, s], Fill::Solid(c), 0.0).turned(if c == accent { 0.0 } else { 90.0 }).faded(0.9);
        }
        k.words(140.0, 340.0, w - 280.0, "YOU ARE INVITED", 38.0, accent, false).align(Align::Center).spacing(260.0);
        k.title(140.0, 430.0, w - 280.0, "Summer party", 130.0).align(Align::Center);
        k.rule([w / 2.0 - 60.0, 770.0], [w / 2.0 + 60.0, 770.0], 5.0, accent);
        let ink = k.c(INK);
        k.words(140.0, 820.0, w - 280.0, "Friday, June 12\n6 pm until late", 48.0, ink, true).align(Align::Center);
        k.body(190.0, 980.0, w - 380.0, "Bring your family. Food and music are on us.", 34.0).align(Align::Center);
        k.words(140.0, 1130.0, w - 280.0, "RSVP  +63 900 000 0000", 32.0, accent, true).align(Align::Center);
    })
}

fn menu() -> Design {
    single("Menu", 12, 2, |l| Fill::Solid(l.colors[BG]), |k, [w, h]| {
        let (accent, ink) = (k.c(ACCENT), k.c(INK));
        k.block([0.0, 0.0, 60.0, h], ACCENT, 0.0);
        k.icon(150.0, 110.0, 110.0, "Coffee", accent);
        k.title(300.0, 100.0, 820.0, "Our menu", 120.0);
        for (s, (name, dishes)) in [("Coffee", [("Espresso", "80"), ("Cappuccino", "120"), ("Iced latte", "135"), ("Cold brew", "140")]), ("Bakery", [("Croissant", "95"), ("Banana bread", "85"), ("Cheese roll", "75"), ("Chocolate cake", "150")]), ("Meals", [("Tapsilog", "180"), ("Club sandwich", "190"), ("Chicken pasta", "210"), ("Garden salad", "160")])].into_iter().enumerate() {
            let y = 330.0 + s as f32 * 440.0;
            k.words(150.0, y, 700.0, name, 58.0, accent, true);
            k.rule([150.0, y + 84.0], [w - 90.0, y + 84.0], 2.0, k.look.colors[QUIET]);
            for (i, (dish, price)) in dishes.into_iter().enumerate() {
                let y = y + 110.0 + i as f32 * 68.0;
                k.words(150.0, y, 700.0, dish, 36.0, ink, false);
                k.words(w - 390.0, y, 300.0, &format!("₱{price}"), 36.0, ink, true).align(Align::Right);
            }
        }
    })
}

fn business_card() -> Design {
    single("Business card", 6, 11, |l| Fill::Solid(l.colors[BG]), |k, [w, h]| {
        let (accent, second, ink) = (k.c(ACCENT), k.c(SECOND), k.c(INK));
        k.shape(ShapeKind::Rect, [0.0, 0.0, 330.0, h], Fill::Gradient { from: accent, to: second, angle: 70.0, radial: false }, 0.0);
        let pale = k.on(ACCENT);
        k.icon(95.0, 215.0, 140.0, "Building", pale);
        k.title(390.0, 110.0, 600.0, "First Last", 72.0);
        k.words(390.0, 200.0, 600.0, "Position", 32.0, accent, true);
        for (i, (icon, text)) in [("Phone", "+63 900 000 0000"), ("Mail", "name@company.com"), ("Location", "Street 1, City")].into_iter().enumerate() {
            let y = 320.0 + i as f32 * 62.0;
            k.icon(390.0, y, 36.0, icon, accent);
            k.words(446.0, y - 1.0, w - 500.0, text, 28.0, ink, false);
        }
    })
}

fn poster() -> Design {
    single("Event poster", 1, 5, |l| Fill::Solid(l.colors[BG]), |k, [w, h]| {
        let (accent, second, bg, ink) = (k.c(ACCENT), k.c(SECOND), k.c(BG), k.c(INK));
        k.shape(ShapeKind::Ellipse, [-300.0, 100.0, w + 600.0, w + 600.0], Fill::Gradient { from: accent, to: bg, angle: 0.0, radial: true }, 0.0).faded(0.8);
        for (i, r) in [1250.0f32, 1000.0, 750.0, 500.0].into_iter().enumerate() {
            let item = k.shape(ShapeKind::Ellipse, [w / 2.0 - r / 2.0, 1180.0 - r / 2.0, r, r], if i == 3 { Fill::Gradient { from: second, to: accent, angle: 60.0, radial: false } } else { Fill::None }, 0.0);
            if let Kind::Shape(s) = &mut item.kind {
                s.border = Border { width: if i == 3 { 0.0 } else { 6.0 }, color: if i % 2 == 0 { second } else { ink }, dash: Dash::Solid };
            }
        }
        k.icon(w / 2.0 - 110.0, 1070.0, 220.0, "Music", bg);
        k.words(130.0, 150.0, w - 260.0, "LIVE", 340.0, ink, true).align(Align::Center).spacing(60.0);
        k.words(130.0, 1880.0, w - 260.0, "NIGHT OF MUSIC", 150.0, ink, true).align(Align::Center);
        k.words(130.0, 2070.0, w - 260.0, "Saturday, August 22  ·  8 pm  ·  City Hall", 54.0, second, true).align(Align::Center);
        k.body(130.0, h - 250.0, w - 260.0, "Tickets at the door and online", 44.0).align(Align::Center);
    })
}

/// The simple designs; the others are in `premium`.
const PLAIN: [Template; 15] = [
    Template { name: "Business pitch", group: "Presentations", words: "", source: Source::Plain(|| deck("Business pitch", 0, Decor::Soft, &[(Layout::Title, "Your business, one step ahead"), (Layout::Bullets, "The problem"), (Layout::PictureText, "Our answer"), (Layout::Process, ""), (Layout::Numbers, "Proof that it works"), (Layout::Chart, "Growing every quarter"), (Layout::Team, ""), (Layout::Closing, "")])) },
    Template { name: "Tech keynote", group: "Presentations", words: "", source: Source::Plain(|| deck("Tech keynote", 1, Decor::Night, &[(Layout::Title, "The next version is here"), (Layout::Section, "Why now"), (Layout::Numbers, "Faster in every way"), (Layout::PictureText, "See it in action"), (Layout::Columns, "Before and after"), (Layout::Timeline, "Release plan"), (Layout::Closing, "")])) },
    Template { name: "Editorial", group: "Presentations", words: "", source: Source::Plain(|| deck("Editorial", 2, Decor::Print, &[(Layout::Title, "Stories worth telling"), (Layout::Quote, ""), (Layout::PictureText, "The first chapter"), (Layout::Gallery, ""), (Layout::Bullets, "What we take with us"), (Layout::Closing, "The end")])) },
    Template { name: "Sales report", group: "Presentations", words: "", source: Source::Plain(|| deck("Sales report", 3, Decor::Market, &[(Layout::Title, "Sales report"), (Layout::Agenda, ""), (Layout::Numbers, "The month at a glance"), (Layout::Chart, "Sales by quarter"), (Layout::Table, "Branches compared"), (Layout::Share, ""), (Layout::Bullets, "What we do next"), (Layout::Closing, "")])) },
    Template { name: "Training", group: "Presentations", words: "", source: Source::Plain(|| deck("Training", 4, Decor::Garden, &[(Layout::Title, "Welcome to the training"), (Layout::Agenda, "What you will learn"), (Layout::Section, "The basics"), (Layout::Process, "Step by step"), (Layout::Columns, "Do and don't"), (Layout::Bullets, "Remember this"), (Layout::Closing, "Well done!")])) },
    Template { name: "Bold minimal", group: "Presentations", words: "", source: Source::Plain(|| deck("Bold minimal", 5, Decor::Swiss, &[(Layout::Title, "Less is more"), (Layout::Quote, ""), (Layout::Numbers, "Facts"), (Layout::Gallery, "Work"), (Layout::Timeline, "Plan"), (Layout::Closing, "Thanks")])) },
    Template { name: "Sale post", group: "Social media", words: "", source: Source::Plain(sale_post) },
    Template { name: "New arrival story", group: "Social media", words: "", source: Source::Plain(story) },
    Template { name: "Invitation", group: "Cards", words: "", source: Source::Plain(invitation) },
    Template { name: "Store flyer", group: "Print", words: "", source: Source::Plain(flyer) },
    Template { name: "Price sign", group: "Print", words: "", source: Source::Plain(price_card) },
    Template { name: "Certificate", group: "Documents", words: "award diploma", source: Source::Plain(certificate) },
    Template { name: "Event poster", group: "Print", words: "", source: Source::Plain(poster) },
    Template { name: "Menu", group: "Print", words: "", source: Source::Plain(menu) },
    Template { name: "Business card", group: "Cards", words: "", source: Source::Plain(business_card) },
];

/// All designs, the premium ones first.
pub fn all() -> &'static [Template] {
    static ALL: OnceLock<Vec<Template>> = OnceLock::new();
    ALL.get_or_init(|| premium::templates().into_iter().chain(super::fresh::templates()).chain(PLAIN).collect())
}

pub fn groups() -> Vec<&'static str> {
    let mut out = Vec::new();
    for t in all() {
        if !out.contains(&t.group) {
            out.push(t.group);
        }
    }
    out
}

impl Template {
    /// All pages, in the look the design was made for or in another one.
    pub fn make(&self, look: Option<&Look>) -> Design {
        self.pages(look, 0, usize::MAX)
    }

    /// Only one page, which is all a preview needs.
    pub fn page(&self, look: Option<&Look>, n: usize) -> Design {
        self.pages(look, n, 1)
    }

    fn pages(&self, look: Option<&Look>, first: usize, most: usize) -> Design {
        match self.source {
            Source::Plain(make) => {
                let mut d = make();
                d.slides = d.slides.into_iter().skip(first).take(most).collect();
                if let Some(look) = look {
                    d.restyle(look.clone());
                }
                d
            }
            Source::Pages(own, size, pages) => {
                let look = look.cloned().unwrap_or_else(|| self::look(own));
                let (_, _, size, pt) = SIZES[size];
                let mut assets = Assets::new();
                let slides = pages.iter().skip(first).take(most).map(|draw| {
                    let mut k = Kit::new(&look);
                    k.size = size;
                    draw(&mut k);
                    assets.append(&mut k.assets);
                    let transition = if pages.len() > 1 { k.way } else { Transition::None };
                    Slide { fill: k.back, picture: k.picture.0, picture_alpha: k.picture.1, items: k.items, transition, ..Default::default() }
                });
                let slides = slides.collect();
                Design { name: self.name.into(), size, pt, look, slides, assets, ..Default::default() }
            }
        }
    }

    /// The style it was made for.
    pub fn look(&self) -> Look {
        match self.source {
            Source::Plain(make) => {
                static KNOWN: OnceLock<HashMap<&'static str, Look>> = OnceLock::new();
                let known = KNOWN.get_or_init(|| all().iter().filter_map(|t| if let Source::Plain(make) = t.source { Some((t.name, make().look)) } else { None }).collect());
                known.get(self.name).cloned().unwrap_or_else(|| make().look)
            }
            Source::Pages(own, ..) => self::look(own),
        }
    }

    /// Number of pages, and their width and height.
    fn facts(&self) -> (usize, P) {
        static KNOWN: OnceLock<HashMap<&'static str, (usize, P)>> = OnceLock::new();
        match self.source {
            Source::Plain(_) => {
                let known = KNOWN.get_or_init(|| {
                    let plain = all().iter().filter_map(|t| if let Source::Plain(make) = t.source { Some((t.name, make())) } else { None });
                    plain.map(|(name, d)| (name, (d.slides.len(), d.size))).collect()
                });
                known.get(self.name).copied().unwrap_or((1, SIZES[0].2))
            }
            Source::Pages(_, size, pages) => (pages.len(), SIZES[size].2),
        }
    }

    pub fn count(&self) -> usize {
        self.facts().0
    }

    pub fn size(&self) -> P {
        self.facts().1
    }

    /// True when words are in its name, group or keywords.
    pub fn fits(&self, words: &str) -> bool {
        let all = format!("{} {} {}", self.name, self.group, self.words).to_lowercase();
        words.to_lowercase().split_whitespace().all(|w| all.contains(w))
    }

    pub fn premium(&self) -> bool {
        matches!(self.source, Source::Pages(..))
    }
}

// -------------------------------------------------------------------------------------------------------
// Components


/// A component in the colours of a look, for a slide 1920 units wide. Its corner is at the origin.
pub(super) fn component(i: usize, k: &mut Kit) {
    let (accent, second, ink, quiet) = (k.c(ACCENT), k.c(SECOND), k.c(INK), k.c(QUIET));
    match i {
        0 => {
            k.label(ShapeKind::Rect, [0.0, 0.0, 340.0, 92.0], ACCENT, 46.0, "Click here", 34.0).shade(24.0, 10.0, 0.25);
        }
        1 => {
            k.block([0.0, 0.0, 440.0, 320.0], SURFACE, 36.0);
            k.icon(44.0, 44.0, 60.0, "Growth", accent);
            k.words(44.0, 124.0, 360.0, "87%", 104.0, ink, true);
            k.words(44.0, 246.0, 360.0, "of what we planned", 30.0, quiet, false);
        }
        2 => {
            k.block([0.0, 0.0, 520.0, 420.0], SURFACE, 36.0);
            k.block([44.0, 44.0, 96.0, 96.0], ACCENT, 28.0);
            let on = k.on(ACCENT);
            k.icon(68.0, 68.0, 48.0, "Idea", on);
            k.words(44.0, 176.0, 430.0, "Card title", 44.0, ink, true);
            k.words(44.0, 242.0, 430.0, "Two or three lines that explain the idea in simple words.", 30.0, quiet, false);
        }
        3 => {
            k.block([0.0, 0.0, 12.0, 260.0], ACCENT, 6.0);
            k.words(56.0, 0.0, 800.0, "“A sentence that is worth repeating.”", 58.0, ink, true);
            k.words(56.0, 190.0, 800.0, "Name, role", 32.0, quiet, false);
        }
        4 => {
            for (n, name) in ["Plan", "Build", "Launch"].into_iter().enumerate() {
                k.label(ShapeKind::Step, [n as f32 * 350.0, 0.0, 380.0, 130.0], if n == 1 { SECOND } else { ACCENT }, 0.0, name, 36.0);
            }
        }
        5 => {
            let line = k.c(SURFACE);
            k.rule([22.0, 90.0], [1100.0, 90.0], 8.0, line);
            for (n, (date, name)) in [("2024", "Idea"), ("2025", "First store"), ("2026", "Growth"), ("2027", "New markets")].into_iter().enumerate() {
                let x = n as f32 * 300.0;
                k.words(x, 0.0, 280.0, date, 34.0, accent, true);
                k.shape(ShapeKind::Ellipse, [x, 68.0, 44.0, 44.0], Fill::Solid(if n == 2 { second } else { accent }), 0.0);
                k.words(x, 130.0, 280.0, name, 30.0, ink, false);
            }
        }
        6 => {
            k.frame([0.0, 0.0, 180.0, 180.0], ShapeKind::Ellipse, 0.0);
            k.words(216.0, 34.0, 520.0, "First Last", 48.0, ink, true);
            k.words(216.0, 98.0, 520.0, "Store manager", 32.0, quiet, false);
        }
        7 => {
            for (n, text) in ["First thing to do", "Second thing to do", "Third thing to do"].into_iter().enumerate() {
                let y = n as f32 * 84.0;
                k.icon(0.0, y, 52.0, "Check circle", accent);
                k.words(80.0, y + 2.0, 640.0, text, 36.0, ink, false);
            }
        }
        8 => {
            k.block([0.0, 0.0, 860.0, 170.0], SURFACE, 28.0);
            k.block([0.0, 28.0, 10.0, 114.0], SECOND, 5.0);
            k.icon(48.0, 53.0, 64.0, "Info", second);
            k.words(146.0, 38.0, 680.0, "Good to know", 36.0, ink, true);
            k.words(146.0, 88.0, 680.0, "Something people should not miss.", 30.0, quiet, false);
        }
        9 => {
            k.block([0.0, 0.0, 460.0, 640.0], SURFACE, 40.0).shade(40.0, 16.0, 0.15);
            k.words(48.0, 48.0, 360.0, "Standard", 38.0, accent, true);
            k.words(48.0, 108.0, 380.0, "₱499", 100.0, ink, true);
            k.words(48.0, 226.0, 360.0, "per month", 28.0, quiet, false);
            k.words(48.0, 298.0, 370.0, "Everything in Basic\nTen users\nPhone support", 30.0, ink, false).list(List::Bullets);
            k.label(ShapeKind::Rect, [48.0, 520.0, 364.0, 78.0], ACCENT, 39.0, "Choose", 32.0);
        }
        10 => {
            k.shape(ShapeKind::Rect, [0.0, 0.0, 1920.0, 160.0], Fill::Gradient { from: accent, to: second, angle: 0.0, radial: false }, 0.0);
            let on = k.on(ACCENT);
            k.words(120.0, 42.0, 1400.0, "Title of this slide", 64.0, on, true);
        }
        11 => {
            k.label(ShapeKind::Burst, [0.0, 0.0, 320.0, 320.0], SECOND, 0.0, "-30%", 76.0).turned(-10.0).shade(20.0, 8.0, 0.25);
        }
        12 => {
            k.words(0.0, 0.0, 500.0, "Progress", 32.0, ink, true);
            k.words(440.0, 0.0, 260.0, "70%", 32.0, accent, true).align(Align::Right);
            k.block([0.0, 56.0, 700.0, 28.0], SURFACE, 14.0);
            k.block([0.0, 56.0, 490.0, 28.0], ACCENT, 14.0);
        }
        13 => {
            for (n, (icon, text)) in [("Phone", "+63 900 000 0000"), ("Mail", "name@company.com"), ("Location", "Street 1, City")].into_iter().enumerate() {
                let y = n as f32 * 92.0;
                k.block([0.0, y, 72.0, 72.0], ACCENT, 36.0);
                let on = k.on(ACCENT);
                k.icon(19.0, y + 19.0, 34.0, icon, on);
                k.words(100.0, y + 13.0, 600.0, text, 34.0, ink, false);
            }
        }
        14 => {
            k.block([0.0, 0.0, 240.0, 260.0], SURFACE, 32.0);
            k.label(ShapeKind::Rect, [0.0, 0.0, 240.0, 76.0], ACCENT, 32.0, "MARCH", 32.0);
            k.words(0.0, 96.0, 240.0, "24", 118.0, ink, true).align(Align::Center);
        }
        _ => {
            for n in 0..5 {
                k.shape(ShapeKind::Star5, [n as f32 * 82.0, 0.0, 70.0, 68.0], Fill::Solid(if n < 4 { second } else { k.look.colors[SURFACE] }), 0.0);
            }
            k.words(430.0, 8.0, 260.0, "4.0 of 5", 38.0, ink, true);
        }
    }
}

/// Text in mixed styles for the Text panel: a heading with a line below.
pub fn text_pair(look: &Look, w: f32) -> Text {
    let k = Kit::new(look);
    let (head, body) = (k.style(w * 0.05, k.c(INK), true), k.style(w * 0.018, k.c(QUIET), false));
    Text { runs: vec![Run { text: "Headline\n".into(), style: head }, Run { text: "A line below that says a little more.".into(), style: body }], ..Default::default() }
}
