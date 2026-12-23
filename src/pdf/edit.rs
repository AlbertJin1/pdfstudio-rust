//! Edit PDF engine: reads a page's existing text/image objects, applies edits to them (move, delete,
//! change text and style) directly in the content stream, and writes newly added items as native PDF objects.
//! All coordinates in this module are *display* points: origin top-left of the page as shown, y down.

use std::collections::{BTreeMap, HashMap};
use std::io::Cursor;
use std::sync::Arc;

use anyhow::{Result, anyhow};
use pdfium_render::prelude::*;

pub use super::blocks::{self, ExistingKind, ExistingObject, FontSrc, PageObjects, Piece, Rich, Style, TextAlign, TextBlock, TextChange};
use super::blocks::BlockLine;
use super::geometry::{PageFrame, is_win_ansi};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Hash)]
pub enum FontChoice {
    #[default]
    Sans,
    Serif,
    Mono,
    /// A font installed on this computer: index into [`crate::fonts::system_fonts`].
    System(u16),
}

impl FontChoice {
    /// Every font that can be used on this computer, by name.
    pub fn all() -> Vec<FontChoice> {
        let mut fonts = vec![FontChoice::Sans, FontChoice::Serif, FontChoice::Mono];
        fonts.extend((0..crate::fonts::system_fonts().len() as u16).map(FontChoice::System));
        fonts.sort_by_key(|f| f.label().to_lowercase());
        fonts
    }
    pub fn label(self) -> &'static str {
        match self {
            FontChoice::Sans => "Arial / Helvetica",
            FontChoice::Serif => "Times New Roman",
            FontChoice::Mono => "Courier",
            FontChoice::System(i) => &crate::fonts::system_fonts()[i as usize].name,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ItemKind {
    Text,
    Image,
    Signature,
    Highlight,
    Underline,
    Strike,
    Draw,
    Rect,
    Ellipse,
    Line,
    Whiteout,
    Stamp,
    Note,
}

impl ItemKind {
    pub fn label(self) -> &'static str {
        match self {
            ItemKind::Text => "Text",
            ItemKind::Image => "Image",
            ItemKind::Signature => "Signature",
            ItemKind::Highlight => "Highlight",
            ItemKind::Underline => "Underline",
            ItemKind::Strike => "Strikeout",
            ItemKind::Draw => "Freehand",
            ItemKind::Rect => "Rectangle",
            ItemKind::Ellipse => "Oval",
            ItemKind::Line => "Line",
            ItemKind::Whiteout => "Whiteout",
            ItemKind::Stamp => "Stamp",
            ItemKind::Note => "Note",
        }
    }
    pub fn has_text(self) -> bool {
        matches!(self, ItemKind::Text | ItemKind::Stamp | ItemKind::Note)
    }
}

pub struct EmbeddedImage {
    pub bytes: Vec<u8>,
    pub jpeg: bool,
    pub width: u32,
    pub height: u32,
}

impl std::fmt::Debug for EmbeddedImage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "EmbeddedImage({}x{}, {} bytes)", self.width, self.height, self.bytes.len())
    }
}

impl EmbeddedImage {
    pub fn from_bytes(bytes: Vec<u8>) -> Result<Arc<EmbeddedImage>> {
        let format = image::guess_format(&bytes).map_err(|_| anyhow!("Unsupported image format."))?;
        let decoded = image::load_from_memory(&bytes).map_err(|e| anyhow!("The image could not be read: {e}"))?;
        Ok(Arc::new(EmbeddedImage { jpeg: format == image::ImageFormat::Jpeg, width: decoded.width(), height: decoded.height(), bytes }))
    }

    pub fn from_rgba(image: &image::RgbaImage) -> Arc<EmbeddedImage> {
        let mut bytes = Vec::new();
        let _ = image::DynamicImage::ImageRgba8(image.clone()).write_to(&mut Cursor::new(&mut bytes), image::ImageFormat::Png);
        Arc::new(EmbeddedImage { bytes, jpeg: false, width: image.width(), height: image.height() })
    }
}

#[derive(Clone, Debug)]
pub struct Item {
    pub id: u64,
    pub kind: ItemKind,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub color: [u8; 3],
    pub fill: Option<[u8; 3]>,
    pub stroke_width: f32,
    pub opacity: f32,
    pub size: f32,
    pub bold: bool,
    pub italic: bool,
    pub font: FontChoice,
    pub text: String,
    /// Absolute display points for freehand strokes and the two ends of a line.
    pub points: Vec<[f32; 2]>,
    pub image: Option<Arc<EmbeddedImage>>,
    /// Text items: wrap to the box width (set when the box was drawn or resized); otherwise one line per paragraph.
    pub wrap: bool,
    pub align: TextAlign,
    /// Distance between lines, in font sizes.
    pub leading: f32,
}

impl PartialEq for Item {
    fn eq(&self, o: &Self) -> bool {
        self.id == o.id
            && self.kind == o.kind
            && [self.x, self.y, self.w, self.h, self.stroke_width, self.opacity, self.size] == [o.x, o.y, o.w, o.h, o.stroke_width, o.opacity, o.size]
            && self.color == o.color
            && self.fill == o.fill
            && self.bold == o.bold
            && self.italic == o.italic
            && self.font == o.font
            && self.text == o.text
            && self.points == o.points
            && self.wrap == o.wrap
            && self.align == o.align
            && self.leading == o.leading
            && match (&self.image, &o.image) {
                (Some(a), Some(b)) => Arc::ptr_eq(a, b),
                (None, None) => true,
                _ => false,
            }
    }
}

impl Item {
    pub fn new(kind: ItemKind, x: f32, y: f32, w: f32, h: f32) -> Self {
        Item {
            id: crate::workspace::next_id(),
            kind,
            x,
            y,
            w,
            h,
            color: [0, 0, 0],
            fill: None,
            stroke_width: 1.5,
            opacity: 1.0,
            size: 14.0,
            bold: false,
            italic: false,
            font: FontChoice::Sans,
            text: String::new(),
            points: Vec::new(),
            image: None,
            wrap: false,
            align: TextAlign::Left,
            leading: LINE_HEIGHT,
        }
    }

    pub fn rect(&self) -> [f32; 4] {
        [self.x, self.y, self.w, self.h]
    }

    pub fn translate(&mut self, dx: f32, dy: f32) {
        self.x += dx;
        self.y += dy;
        for p in &mut self.points {
            p[0] += dx;
            p[1] += dy;
        }
    }

    /// Resizes to a new rectangle, scaling freehand/line points with it.
    pub fn set_rect(&mut self, r: [f32; 4]) {
        let (ox, oy, ow, oh) = (self.x, self.y, self.w.max(0.01), self.h.max(0.01));
        for p in &mut self.points {
            p[0] = r[0] + (p[0] - ox) / ow * r[2];
            p[1] = r[1] + (p[1] - oy) / oh * r[3];
        }
        self.x = r[0];
        self.y = r[1];
        self.w = r[2].max(1.0);
        self.h = r[3].max(1.0);
    }

    pub fn update_bounds_from_points(&mut self) {
        if self.points.is_empty() {
            return;
        }
        let pad = self.stroke_width / 2.0;
        let min_x = self.points.iter().map(|p| p[0]).fold(f32::MAX, f32::min) - pad;
        let max_x = self.points.iter().map(|p| p[0]).fold(f32::MIN, f32::max) + pad;
        let min_y = self.points.iter().map(|p| p[1]).fold(f32::MAX, f32::min) - pad;
        let max_y = self.points.iter().map(|p| p[1]).fold(f32::MIN, f32::max) + pad;
        self.x = min_x;
        self.y = min_y;
        self.w = (max_x - min_x).max(1.0);
        self.h = (max_y - min_y).max(1.0);
    }

    /// The item's text as a paragraph, so new and existing text are laid out by the same code.
    pub fn block(&self) -> TextBlock {
        let (font, bold, italic) = self.face();
        let style = Style { font: FontSrc::Choice(font), size: self.size, color: self.color, alpha: 255, bold, italic, stretch: 1.0 };
        let mut rich = Rich::from_chars(self.text.chars().map(|c| (c, style)));
        if rich.spans.is_empty() {
            rich.spans.push((0, style));
        }
        let (pad, width) = match self.kind {
            ItemKind::Text => (0.0, self.wrap.then_some(self.w)),
            _ => (6.0, Some((self.w - 12.0).max(10.0))),
        };
        let align = if self.kind == ItemKind::Stamp { TextAlign::Center } else { self.align };
        let top = match self.kind {
            ItemKind::Text => self.y,
            ItemKind::Stamp => {
                let change = TextChange { rich: rich.clone(), align, leading: self.leading, width };
                let empty = TextBlock { rich: rich.clone(), lines: Vec::new(), origin: [0.0; 2], angle: 0.0, align, leading: self.leading, width, indent: 0.0, advances: Vec::new() };
                let lines = blocks::layout(&PageObjects::default(), &empty, &change).len();
                self.y + (self.h - lines as f32 * self.size * self.leading) / 2.0
            }
            _ => self.y + 5.0,
        };
        // Lines of a box that does not wrap are aligned within the box.
        let frame = BlockLine { start: usize::MAX, end: usize::MAX, x: 0.0, base: 0.0, width: self.w, objects: Vec::new() };
        TextBlock { rich, lines: vec![frame], origin: [self.x + pad, top + self.size * 0.88], angle: 0.0, align, leading: self.leading, width, indent: 0.0, advances: Vec::new() }
    }

    /// Font, bold and italic the item is written with.
    pub fn face(&self) -> (FontChoice, bool, bool) {
        match self.kind {
            ItemKind::Stamp => (FontChoice::Sans, true, false),
            ItemKind::Note => (FontChoice::Sans, false, false),
            _ => (self.font, self.bold, self.italic),
        }
    }

    /// Laid-out lines: text, x position and baseline in display points.
    pub fn lines(&self) -> Vec<(String, f32, f32)> {
        let block = self.block();
        let chars: Vec<char> = block.rich.text.chars().collect();
        blocks::layout(&PageObjects::default(), &block, &block.change())
            .iter()
            .map(|l| (chars[l.start..l.end].iter().collect(), block.origin[0] + l.x, block.origin[1] + l.base))
            .collect()
    }

    /// For text items: grow the box to fit the text.
    pub fn fit_text(&mut self) {
        if self.kind != ItemKind::Text {
            return;
        }
        let lines = self.lines();
        let widest = lines.iter().map(|l| measure(&l.0, self.font, self.bold, self.italic, self.size)).fold(0.0f32, f32::max);
        self.w = if self.wrap { self.w.max(self.size) } else { (widest + 2.0).max(self.size) };
        self.h = lines.len().max(1) as f32 * self.size * self.leading;
    }
}

pub const LINE_HEIGHT: f32 = 1.2;

fn metrics(font: FontChoice, bold: bool, italic: bool) -> &'static ab_glyph::FontRef<'static> {
    match font {
        FontChoice::Serif => crate::fonts::font_ref(true, bold, italic),
        FontChoice::System(i) => crate::fonts::system_ref(i, bold, italic).unwrap_or_else(|| crate::fonts::font_ref(false, bold, italic)),
        _ => crate::fonts::font_ref(false, bold, italic),
    }
}

/// Width of one character as written to the PDF (which has no kerning).
pub fn char_width(ch: char, font: FontChoice, bold: bool, italic: bool, size: f32) -> f32 {
    use ab_glyph::Font;
    if font == FontChoice::Mono {
        return size * 0.6;
    }
    let font = metrics(writer_for(ch, font, bold, italic), bold, italic);
    font.h_advance_unscaled(font.glyph_id(ch)) / font.units_per_em().unwrap_or(2048.0) * size
}

/// The font that really writes a character: the bundled one stands in for what an installed font lacks.
pub fn writer_for(ch: char, font: FontChoice, bold: bool, italic: bool) -> FontChoice {
    match font {
        FontChoice::System(i) if crate::fonts::pdf_face(i, bold, italic).is_none_or(|f| f.letter(ch).is_none()) => FontChoice::Sans,
        _ => font,
    }
}

pub fn measure(text: &str, font: FontChoice, bold: bool, italic: bool, size: f32) -> f32 {
    text.chars().map(|c| char_width(c, font, bold, italic, size)).sum()
}

/// Splits text into parts the chosen font can write and parts that need the bundled one (like ₱ in Georgia).
fn writable(text: &str, font: FontChoice, bold: bool, italic: bool) -> Vec<(FontChoice, String)> {
    let face = match font {
        FontChoice::System(i) => crate::fonts::pdf_face(i, bold, italic),
        _ => None,
    };
    let Some(face) = face else { return vec![(font, text.to_string())] };
    let mut out: Vec<(FontChoice, String)> = Vec::new();
    for ch in text.chars() {
        let (choice, ch) = face.letter(ch).map(|c| (font, c)).unwrap_or((FontChoice::Sans, ch));
        match out.last_mut() {
            Some(part) if part.0 == choice => part.1.push(ch),
            _ => out.push((choice, ch.to_string())),
        }
    }
    out
}

/// Where an existing image or shape goes: turned and flipped within its box, then fitted to `rect`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placement {
    pub rect: [f32; 4],
    /// Clockwise quarter turns.
    pub turns: u8,
    pub flip_h: bool,
    pub flip_v: bool,
}

/// An edit to something that already exists in the PDF.
#[derive(Clone, Debug)]
pub struct ObjEdit {
    pub index: usize,
    pub dx: f32,
    pub dy: f32,
    pub deleted: bool,
    pub text: Option<TextChange>,
    pub place: Option<Placement>,
    pub image: Option<Arc<EmbeddedImage>>,
    /// 1 = in front of everything else on the page, -1 = behind it.
    pub order: i8,
}

impl PartialEq for ObjEdit {
    fn eq(&self, o: &Self) -> bool {
        let same_image = match (&self.image, &o.image) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        };
        same_image && (self.index, self.dx, self.dy, self.deleted, self.order, self.place) == (o.index, o.dx, o.dy, o.deleted, o.order, o.place) && self.text == o.text
    }
}

impl ObjEdit {
    pub fn new(index: usize) -> Self {
        ObjEdit { index, dx: 0.0, dy: 0.0, deleted: false, text: None, place: None, image: None, order: 0 }
    }
    pub fn is_noop(&self) -> bool {
        !self.deleted && self.text.is_none() && self.place.is_none() && self.image.is_none() && self.order == 0 && self.dx.abs() < 0.01 && self.dy.abs() < 0.01
    }
}

/// Where an existing object is after an edit.
pub fn edited_rect(page: &PageObjects, object: &ExistingObject, edit: Option<&ObjEdit>) -> [f32; 4] {
    let Some(edit) = edit else { return object.rect };
    let mut rect = match (&object.kind, &edit.text, &edit.place) {
        (ExistingKind::Text(block), Some(change), _) => blocks::bounds(page, block, Some(change)),
        (_, _, Some(place)) => place.rect,
        _ => object.rect,
    };
    rect[0] += edit.dx;
    rect[1] += edit.dy;
    rect
}

/// The picture of an existing image as it is shown on the page.
pub fn extract_image(bytes: &[u8], password: Option<&str>, page: usize, index: usize) -> Result<image::DynamicImage> {
    let doc = crate::engine::load(bytes, password)?;
    let page = doc.pages().get(page as PdfPageIndex).map_err(|e| anyhow!("{e:?}"))?;
    let object = page.objects().get(index).map_err(|e| anyhow!("{e:?}"))?;
    let image = object.as_image_object().ok_or_else(|| anyhow!("This is not an image."))?;
    // The raw pixels keep full resolution; the processed form is only needed for a transparency mask.
    let raw = image.get_raw_image();
    let processed = match &raw {
        Ok(raw) => image.get_processed_image_with_size(&doc, raw.width() as Pixels, raw.height() as Pixels),
        Err(_) => image.get_processed_image(&doc),
    };
    match (raw, processed) {
        (Ok(raw), Ok(processed)) if !has_transparency(&processed) => Ok(raw),
        (_, Ok(processed)) => Ok(processed),
        (Ok(raw), _) => Ok(raw),
        (Err(e), _) => Err(anyhow!("The image could not be read: {e:?}")),
    }
}

fn has_transparency(image: &image::DynamicImage) -> bool {
    image.color().has_alpha() && image.to_rgba8().pixels().any(|p| p[3] < 250)
}

type FontKey = (FontChoice, bool, bool, bool);

struct FontCache {
    tokens: HashMap<FontKey, PdfFontToken>,
}

impl FontCache {
    /// Standard-14 fonts for WinAnsi text (no embedding needed), bundled TrueType otherwise.
    fn token(&mut self, doc: &mut PdfDocument, font: FontChoice, bold: bool, italic: bool, text: &str) -> Result<PdfFontToken> {
        if let FontChoice::System(i) = font
            && let Some(face) = crate::fonts::pdf_face(i, bold, italic)
        {
            let key = (font, bold, italic, true);
            if let Some(token) = self.tokens.get(&key) {
                return Ok(*token);
            }
            let token = doc.fonts_mut().load_true_type_from_bytes(&face.bytes, true).map_err(|e| anyhow!("{}: {e:?}", font.label()))?;
            self.tokens.insert(key, token);
            return Ok(token);
        }
        let font = if matches!(font, FontChoice::System(_)) { FontChoice::Sans } else { font };
        let unicode = !is_win_ansi(text);
        let key = (font, bold, italic, unicode);
        if let Some(token) = self.tokens.get(&key) {
            return Ok(*token);
        }
        let fonts = doc.fonts_mut();
        let token = if !unicode {
            match (font, bold, italic) {
                (FontChoice::Sans | FontChoice::System(_), false, false) => fonts.helvetica(),
                (FontChoice::Sans | FontChoice::System(_), true, false) => fonts.helvetica_bold(),
                (FontChoice::Sans | FontChoice::System(_), false, true) => fonts.helvetica_oblique(),
                (FontChoice::Sans | FontChoice::System(_), true, true) => fonts.helvetica_bold_oblique(),
                (FontChoice::Serif, false, false) => fonts.times_roman(),
                (FontChoice::Serif, true, false) => fonts.times_bold(),
                (FontChoice::Serif, false, true) => fonts.times_italic(),
                (FontChoice::Serif, true, true) => fonts.times_bold_italic(),
                (FontChoice::Mono, false, false) => fonts.courier(),
                (FontChoice::Mono, true, false) => fonts.courier_bold(),
                (FontChoice::Mono, false, true) => fonts.courier_oblique(),
                (FontChoice::Mono, true, true) => fonts.courier_bold_oblique(),
            }
        } else {
            let bytes = crate::fonts::bytes_for(font == FontChoice::Serif, bold, italic);
            fonts.load_true_type_from_bytes(bytes, true).map_err(|e| anyhow!("{e:?}"))?
        };
        self.tokens.insert(key, token);
        Ok(token)
    }
}

fn color(rgb: [u8; 3], opacity: f32) -> PdfColor {
    PdfColor::new(rgb[0], rgb[1], rgb[2], (opacity.clamp(0.0, 1.0) * 255.0).round() as u8)
}

type Affine = PdfMatrix;

/// PDF matrix for a mapping given in display coordinates.
fn user_matrix(frame: &PageFrame, map: impl Fn(f32, f32) -> (f32, f32)) -> Affine {
    let through = |x: f32, y: f32| {
        let (dx, dy) = frame.to_display(x, y);
        let (mx, my) = map(dx, dy);
        frame.to_user(mx, my)
    };
    // Sampled over the page rather than one point apart, which keeps rounding errors small.
    const STEP: f32 = 1000.0;
    let (o, x, y) = (through(0.0, 0.0), through(STEP, 0.0), through(0.0, STEP));
    PdfMatrix::new((x.0 - o.0) / STEP, (x.1 - o.1) / STEP, (y.0 - o.0) / STEP, (y.1 - o.1) / STEP, o.0, o.1)
}

fn placed(from: [f32; 4], to: &Placement, x: f32, y: f32) -> (f32, f32) {
    let (mut u, mut v) = ((x - from[0]) / from[2].max(0.01), (y - from[1]) / from[3].max(0.01));
    if to.flip_h {
        u = 1.0 - u;
    }
    if to.flip_v {
        v = 1.0 - v;
    }
    for _ in 0..to.turns % 4 {
        (u, v) = (1.0 - v, u);
    }
    (to.rect[0] + u * to.rect[2], to.rect[1] + v * to.rect[3])
}

fn image_object(doc: &PdfDocument<'static>, image: &EmbeddedImage) -> Result<PdfPageImageObject<'static>> {
    if image.jpeg {
        PdfPageImageObject::new_from_jpeg_reader(doc, Cursor::new(image.bytes.clone())).map_err(|e| anyhow!("{e:?}"))
    } else {
        let decoded = image::load_from_memory(&image.bytes).map_err(|e| anyhow!("{e}"))?;
        PdfPageImageObject::new(doc, &decoded).map_err(|e| anyhow!("{e:?}"))
    }
}

#[derive(Default)]
struct Slot {
    remove: bool,
    order: i8,
    inserts: Vec<PdfPageObject<'static>>,
}

/// Applies edits of existing content on one page. Changes to the object list are made last, from the highest
/// index down, so object indexes stay valid throughout and new objects take the place of the ones they replace.
pub fn apply_edits(doc: &mut PdfDocument<'static>, page_index: usize, edits: &[ObjEdit], fonts_cache: &mut HashMap<FontKey, PdfFontToken>) -> Result<()> {
    if edits.iter().all(|e| e.is_noop()) {
        return Ok(());
    }
    let mut cache = FontCache { tokens: std::mem::take(fonts_cache) };
    let mut page = doc.pages().get(page_index as PdfPageIndex).map_err(|e| anyhow!("{e:?}"))?;
    page.set_content_regeneration_strategy(PdfPageContentRegenerationStrategy::Manual);
    let frame = PageFrame::of(&page);
    let mut content = blocks::extract(&page);
    let own = if edits.iter().any(|e| e.text.is_some() && !e.deleted) { super::ownfont::learn(doc, &mut page, &mut content, false)? } else { Vec::new() };
    let mut slots: BTreeMap<usize, Slot> = BTreeMap::new();

    // Lay out every changed paragraph first.
    struct Rewrite<'a> {
        block: &'a TextBlock,
        edit: &'a ObjEdit,
        at: usize,
        pieces: Vec<(Vec<Piece>, f32)>,
    }
    let mut rewrites: Vec<Rewrite> = Vec::new();
    let shift = |page: &PdfPage, indexes: &[usize], dx: f32, dy: f32| -> Result<()> {
        if dx.abs() < 0.001 && dy.abs() < 0.001 {
            return Ok(());
        }
        let matrix = user_matrix(&frame, |x, y| (x + dx, y + dy));
        for index in indexes {
            let mut object = page.objects().get(*index).map_err(|e| anyhow!("{e:?}"))?;
            object.apply_matrix(matrix).map_err(|e| anyhow!("{e:?}"))?;
        }
        Ok(())
    };
    for edit in edits.iter().filter(|e| !e.is_noop()) {
        let Some(object) = content.get(edit.index) else { continue };
        for index in &object.objects {
            let slot = slots.entry(*index).or_default();
            slot.remove = edit.deleted;
            slot.order = edit.order;
        }
        if edit.deleted {
            continue;
        }
        match &object.kind {
            ExistingKind::Text(block) => {
                let Some(change) = &edit.text else {
                    shift(&page, &object.objects, edit.dx, edit.dy)?;
                    continue;
                };
                let lines = blocks::layout(&content, block, change);
                let chars = change.rich.chars();
                let advances = blocks::advances(&content, block, change);
                let mut kept = vec![false; block.lines.len()];
                let mut fresh = Vec::new();
                for line in &lines {
                    if let Some(k) = line.keep.filter(|k| !kept[*k]) {
                        kept[k] = true;
                        let (from, to) = (block.place(block.lines[k].x, block.lines[k].base), block.place(line.x, line.base));
                        shift(&page, &block.lines[k].objects, to[0] - from[0] + edit.dx, to[1] - from[1] + edit.dy)?;
                    } else {
                        fresh.push((blocks::pieces(&content, block, &chars, &advances, line), line.base));
                    }
                }
                let gone: Vec<usize> = block.lines.iter().zip(&kept).filter(|(_, k)| !**k).flat_map(|(l, _)| l.objects.iter().copied()).collect();
                for index in &gone {
                    slots.entry(*index).or_default().remove = true;
                }
                rewrites.push(Rewrite { block, edit, at: gone.iter().copied().min().unwrap_or(object.index), pieces: fresh });
            }
            ExistingKind::Image { .. } | ExistingKind::Shape => {
                let place = edit.place.unwrap_or(Placement { rect: object.rect, turns: 0, flip_h: false, flip_v: false });
                let matrix = user_matrix(&frame, |x, y| {
                    let (x, y) = placed(object.rect, &place, x, y);
                    (x + edit.dx, y + edit.dy)
                });
                if let Some(image) = &edit.image {
                    let was = page.objects().get(edit.index).and_then(|o| o.matrix()).map_err(|e| anyhow!("{e:?}"))?;
                    let mut fresh = image_object(doc, image)?;
                    fresh.apply_matrix(was).map_err(|e| anyhow!("{e:?}"))?;
                    fresh.apply_matrix(matrix).map_err(|e| anyhow!("{e:?}"))?;
                    let slot = slots.entry(edit.index).or_default();
                    slot.remove = true;
                    slot.inserts.push(PdfPageObject::Image(fresh));
                } else {
                    let mut target = page.objects().get(edit.index).map_err(|e| anyhow!("{e:?}"))?;
                    target.apply_matrix(matrix).map_err(|e| anyhow!("{e:?}"))?;
                }
            }
        }
    }

    for rewrite in &rewrites {
        for (line, base) in &rewrite.pieces {
            for piece in line {
                let style = &piece.style;
                let (token, text) = match piece.pen {
                    blocks::Pen::Own(font, variant) => (own[font as usize][variant as usize], piece.text.clone()),
                    blocks::Pen::Choice(choice, bold, italic) => {
                        let text: String = writable(&piece.text, choice, bold, italic).into_iter().map(|p| p.1).collect();
                        (cache.token(doc, choice, bold, italic, &text)?, text)
                    }
                };
                let mut object = PdfPageTextObject::new(doc, &text, token, PdfPoints::new(style.size)).map_err(|e| anyhow!("{e:?}"))?;
                object.set_fill_color(PdfColor::new(style.color[0], style.color[1], style.color[2], style.alpha)).map_err(|e| anyhow!("{e:?}"))?;
                let [x, y] = rewrite.block.place(piece.x, *base);
                object.apply_matrix(frame.placement(x + rewrite.edit.dx, y + rewrite.edit.dy, rewrite.block.angle, style.stretch, 1.0)).map_err(|e| anyhow!("{e:?}"))?;
                let slot = slots.entry(rewrite.at).or_default();
                slot.order = rewrite.edit.order;
                slot.inserts.push(PdfPageObject::Text(object));
            }
        }
    }

    let (mut front, mut back) = (Vec::new(), Vec::new());
    for (index, slot) in slots.into_iter().rev() {
        let mut moved = Vec::new();
        if slot.remove || slot.order != 0 {
            let object = page.objects_mut().remove_object_at_index(index).map_err(|e| anyhow!("{e:?}"))?;
            if !slot.remove {
                moved.push(object);
            }
        }
        if slot.order == 0 {
            for object in slot.inserts.into_iter().rev() {
                page.objects_mut().insert_object_at_index(index, object).map_err(|e| anyhow!("{e:?}"))?;
            }
        } else {
            moved.extend(slot.inserts);
            let list = if slot.order > 0 { &mut front } else { &mut back };
            list.extend(moved.into_iter().rev());
        }
    }
    for object in front.into_iter().rev() {
        page.objects_mut().add_object(object).map_err(|e| anyhow!("{e:?}"))?;
    }
    for object in back {
        page.objects_mut().insert_object_at_index(0, object).map_err(|e| anyhow!("{e:?}"))?;
    }
    page.regenerate_content().map_err(|e| anyhow!("{e:?}"))?;
    *fonts_cache = cache.tokens;
    Ok(())
}

pub const NOTE_INK: [u8; 3] = [0x55, 0x46, 0x1a];

fn write_lines(doc: &mut PdfDocument<'static>, cache: &mut FontCache, page: &mut PdfPage<'static>, frame: &PageFrame, item: &Item, ink: PdfColor) -> Result<()> {
    let (font, bold, italic) = item.face();
    for (line, mut x, baseline) in item.lines() {
        for (choice, text) in writable(&line, font, bold, italic) {
            let width = measure(&text, choice, bold, italic, item.size);
            if !text.trim().is_empty() {
                // The whole text decides between a standard and the bundled font, so all lines look the same.
                let token = cache.token(doc, choice, bold, italic, if choice == font { &item.text } else { &text })?;
                let mut object = PdfPageTextObject::new(doc, &text, token, PdfPoints::new(item.size)).map_err(|e| anyhow!("{e:?}"))?;
                object.set_fill_color(ink).map_err(|e| anyhow!("{e:?}"))?;
                object.apply_matrix(frame.placement(x, baseline, 0.0, 1.0, 1.0)).map_err(|e| anyhow!("{e:?}"))?;
                page.objects_mut().add_text_object(object).map_err(|e| anyhow!("{e:?}"))?;
            }
            x += width;
        }
    }
    Ok(())
}

/// Writes new items onto a page as native PDF objects.
pub fn apply_items(doc: &mut PdfDocument<'static>, page_index: usize, items: &[Item], fonts_cache: &mut HashMap<FontKey, PdfFontToken>) -> Result<()> {
    if items.is_empty() {
        return Ok(());
    }
    let mut cache = FontCache { tokens: std::mem::take(fonts_cache) };
    let frame = {
        let page = doc.pages().get(page_index as PdfPageIndex).map_err(|e| anyhow!("{e:?}"))?;
        PageFrame::of(&page)
    };
    let user_rect = |r: [f32; 4]| {
        let (ax, ay) = frame.to_user(r[0], r[1]);
        let (bx, by) = frame.to_user(r[0] + r[2], r[1] + r[3]);
        PdfRect::new_from_values(ay.min(by), ax.min(bx), ay.max(by), ax.max(bx))
    };
    let mut page = doc.pages().get(page_index as PdfPageIndex).map_err(|e| anyhow!("{e:?}"))?;
    page.set_content_regeneration_strategy(PdfPageContentRegenerationStrategy::Manual);
    for item in items {
        let stroke = color(item.color, item.opacity);
        let width = PdfPoints::new(item.stroke_width.max(0.25));
        match item.kind {
            ItemKind::Text => {
                write_lines(doc, &mut cache, &mut page, &frame, item, stroke)?;
            }
            ItemKind::Image | ItemKind::Signature => {
                let Some(image) = &item.image else { continue };
                let mut object = image_object(doc, image)?;
                object.apply_matrix(frame.placement(item.x, item.y + item.h, 0.0, item.w, item.h)).map_err(|e| anyhow!("{e:?}"))?;
                if item.opacity < 0.999 {
                    let _ = object.set_fill_color(PdfColor::new(255, 255, 255, (item.opacity * 255.0) as u8));
                }
                page.objects_mut().add_image_object(object).map_err(|e| anyhow!("{e:?}"))?;
            }
            ItemKind::Highlight => {
                let mut path = PdfPagePathObject::new_rect(doc, user_rect(item.rect()), None, None, Some(color(item.color, item.opacity))).map_err(|e| anyhow!("{e:?}"))?;
                let _ = path.set_blend_mode(PdfPageObjectBlendMode::Multiply);
                page.objects_mut().add_path_object(path).map_err(|e| anyhow!("{e:?}"))?;
            }
            ItemKind::Whiteout => {
                let path = PdfPagePathObject::new_rect(
                    doc,
                    user_rect(item.rect()),
                    None,
                    None,
                    Some(PdfColor::new(item.fill.unwrap_or([255, 255, 255])[0], item.fill.unwrap_or([255, 255, 255])[1], item.fill.unwrap_or([255, 255, 255])[2], 255)),
                )
                .map_err(|e| anyhow!("{e:?}"))?;
                page.objects_mut().add_path_object(path).map_err(|e| anyhow!("{e:?}"))?;
            }
            ItemKind::Underline | ItemKind::Strike => {
                let y = if item.kind == ItemKind::Underline { item.y + item.h } else { item.y + item.h / 2.0 };
                let (ax, ay) = frame.to_user(item.x, y);
                let (bx, by) = frame.to_user(item.x + item.w, y);
                let path = PdfPagePathObject::new_line(doc, PdfPoints::new(ax), PdfPoints::new(ay), PdfPoints::new(bx), PdfPoints::new(by), stroke, width).map_err(|e| anyhow!("{e:?}"))?;
                page.objects_mut().add_path_object(path).map_err(|e| anyhow!("{e:?}"))?;
            }
            ItemKind::Line => {
                let (a, b) = match item.points.as_slice() {
                    [a, b, ..] => (*a, *b),
                    _ => ([item.x, item.y], [item.x + item.w, item.y + item.h]),
                };
                let (ax, ay) = frame.to_user(a[0], a[1]);
                let (bx, by) = frame.to_user(b[0], b[1]);
                let path = PdfPagePathObject::new_line(doc, PdfPoints::new(ax), PdfPoints::new(ay), PdfPoints::new(bx), PdfPoints::new(by), stroke, width).map_err(|e| anyhow!("{e:?}"))?;
                page.objects_mut().add_path_object(path).map_err(|e| anyhow!("{e:?}"))?;
            }
            ItemKind::Draw => {
                if item.points.len() < 2 {
                    continue;
                }
                let (sx, sy) = frame.to_user(item.points[0][0], item.points[0][1]);
                let mut path = PdfPagePathObject::new(doc, PdfPoints::new(sx), PdfPoints::new(sy), Some(stroke), Some(width), None).map_err(|e| anyhow!("{e:?}"))?;
                for p in &item.points[1..] {
                    let (x, y) = frame.to_user(p[0], p[1]);
                    path.line_to(PdfPoints::new(x), PdfPoints::new(y)).map_err(|e| anyhow!("{e:?}"))?;
                }
                let _ = path.set_line_cap(PdfPageObjectLineCap::Round);
                let _ = path.set_line_join(PdfPageObjectLineJoin::Round);
                page.objects_mut().add_path_object(path).map_err(|e| anyhow!("{e:?}"))?;
            }
            ItemKind::Rect => {
                let path = PdfPagePathObject::new_rect(doc, user_rect(item.rect()), Some(stroke), Some(width), item.fill.map(|f| color(f, item.opacity))).map_err(|e| anyhow!("{e:?}"))?;
                page.objects_mut().add_path_object(path).map_err(|e| anyhow!("{e:?}"))?;
            }
            ItemKind::Ellipse => {
                let path = PdfPagePathObject::new_ellipse(doc, user_rect(item.rect()), Some(stroke), Some(width), item.fill.map(|f| color(f, item.opacity))).map_err(|e| anyhow!("{e:?}"))?;
                page.objects_mut().add_path_object(path).map_err(|e| anyhow!("{e:?}"))?;
            }
            ItemKind::Stamp | ItemKind::Note => {
                let (fill, border) = if item.kind == ItemKind::Note { (Some(PdfColor::new(0xff, 0xf3, 0xb0, 255)), Some(PdfColor::new(0xd9, 0xb8, 0x3b, 255))) } else { (None, Some(stroke)) };
                let path = PdfPagePathObject::new_rect(doc, user_rect(item.rect()), border, Some(PdfPoints::new(if item.kind == ItemKind::Stamp { item.stroke_width.max(1.5) } else { 0.8 })), fill)
                    .map_err(|e| anyhow!("{e:?}"))?;
                page.objects_mut().add_path_object(path).map_err(|e| anyhow!("{e:?}"))?;
                write_lines(doc, &mut cache, &mut page, &frame, item, if item.kind == ItemKind::Note { color(NOTE_INK, 1.0) } else { stroke })?;
            }
        }
    }
    page.regenerate_content().map_err(|e| anyhow!("{e:?}"))?;
    *fonts_cache = cache.tokens;
    Ok(())
}

fn quarter(degrees: i32) -> PdfPageRenderRotation {
    match degrees.rem_euclid(360) {
        90 => PdfPageRenderRotation::Degrees90,
        180 => PdfPageRenderRotation::Degrees180,
        270 => PdfPageRenderRotation::Degrees270,
        _ => PdfPageRenderRotation::None,
    }
}

/// Opens a document with one page turned clockwise by `rotate` degrees, the way the editor shows it.
fn load_turned(bytes: &[u8], password: Option<&str>, page: usize, rotate: i32) -> Result<PdfDocument<'static>> {
    let doc = crate::engine::load(bytes, password)?;
    if rotate.rem_euclid(360) != 0 {
        let mut page = doc.pages().get(page as PdfPageIndex).map_err(|e| anyhow!("{e:?}"))?;
        let current = PageFrame::of(&page).rotation;
        page.set_rotation(quarter(current + rotate));
    }
    Ok(doc)
}

/// Editable content of one page.
pub fn read_page(bytes: &[u8], password: Option<&str>, page: usize, rotate: i32) -> Result<PageObjects> {
    let doc = load_turned(bytes, password, page, rotate)?;
    let mut page = doc.pages().get(page as PdfPageIndex).map_err(|e| anyhow!("{e:?}"))?;
    let mut content = blocks::extract(&page);
    super::ownfont::learn(&doc, &mut page, &mut content, true)?;
    Ok(content)
}

/// Renders one page with existing-object edits applied (new items are drawn by the UI on top).
pub fn render_edited(bytes: &[u8], password: Option<&str>, page_index: usize, rotate: i32, edits: &[ObjEdit], scale: f32) -> Result<image::RgbaImage> {
    let mut doc = load_turned(bytes, password, page_index, rotate)?;
    let mut cache = HashMap::new();
    apply_edits(&mut doc, page_index, edits, &mut cache)?;
    let page = doc.pages().get(page_index as PdfPageIndex).map_err(|e| anyhow!("{e:?}"))?;
    super::render::render_page_scaled(&page, scale, 0)
}

/// Produces the edited PDF.
pub fn save(bytes: &[u8], password: Option<&str>, edits: &[Vec<ObjEdit>], items: &[Vec<Item>], mut progress: impl FnMut(usize, usize)) -> Result<Vec<u8>> {
    let mut doc = crate::engine::load(bytes, password)?;
    let count = doc.pages().len() as usize;
    let mut cache = HashMap::new();
    for i in 0..count {
        progress(i, count);
        if let Some(page_edits) = edits.get(i) {
            apply_edits(&mut doc, i, page_edits, &mut cache)?;
        }
        if let Some(page_items) = items.get(i) {
            apply_items(&mut doc, i, page_items, &mut cache)?;
        }
    }
    doc.save_to_bytes().map_err(|e| anyhow!("Saving failed: {e:?}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wraps_like_measurement() {
        let mut item = Item::new(ItemKind::Text, 0.0, 0.0, 100.0, 0.0);
        item.text = "The quick brown fox jumps over the lazy dog".into();
        item.size = 12.0;
        item.wrap = true;
        let lines = item.lines();
        assert!(lines.len() > 1);
        for (line, ..) in &lines {
            assert!(measure(line, FontChoice::Sans, false, false, 12.0) <= 101.0, "{line}");
        }
        assert_eq!(lines.iter().map(|l| l.0.as_str()).collect::<Vec<_>>().join(" "), item.text);
    }
}
