//! Edit PDF engine: reads a page's existing text/image objects, applies edits to them (move, delete,
//! change text and style) directly in the content stream, and writes newly added items as native PDF objects.
//! All coordinates in this module are *display* points: origin top-left of the page as shown, y down.

use std::collections::HashMap;
use std::io::Cursor;
use std::sync::Arc;

use anyhow::{Result, anyhow};
use pdfium_render::prelude::*;

use super::geometry::{PageFrame, is_win_ansi};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Hash)]
pub enum FontChoice {
    #[default]
    Sans,
    Serif,
    Mono,
}

impl FontChoice {
    pub fn label(self) -> &'static str {
        match self {
            FontChoice::Sans => "Helvetica / Arial",
            FontChoice::Serif => "Times New Roman",
            FontChoice::Mono => "Courier",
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

    /// Lines of a text item after word wrapping to its box width (0 = no wrapping).
    pub fn lines(&self) -> Vec<String> {
        let width = match self.kind {
            ItemKind::Text if self.wrap => self.w,
            ItemKind::Text => 0.0,
            _ => (self.w - 12.0).max(10.0),
        };
        wrap_text(&self.text, self.font, self.bold, self.italic, self.size, width)
    }

    /// For text items: grow the box to fit the text.
    pub fn fit_text(&mut self) {
        if self.kind != ItemKind::Text {
            return;
        }
        let lines = self.lines();
        let widest = lines.iter().map(|l| measure(l, self.font, self.bold, self.italic, self.size)).fold(0.0f32, f32::max);
        self.w = if self.wrap { self.w.max(self.size) } else { (widest + 2.0).max(self.size) };
        self.h = (lines.len().max(1) as f32 * self.size * LINE_HEIGHT).max(self.size * LINE_HEIGHT);
    }
}

pub const LINE_HEIGHT: f32 = 1.2;

pub fn measure(text: &str, font: FontChoice, bold: bool, italic: bool, size: f32) -> f32 {
    match font {
        FontChoice::Mono => text.chars().count() as f32 * size * 0.6,
        FontChoice::Serif => crate::fonts::measure(crate::fonts::font_ref(true, bold, italic), text, size),
        FontChoice::Sans => crate::fonts::measure(crate::fonts::font_ref(false, bold, italic), text, size),
    }
}

/// Greedy word wrap shared by the editor display and the PDF writer, so both break lines identically.
pub fn wrap_text(text: &str, font: FontChoice, bold: bool, italic: bool, size: f32, width: f32) -> Vec<String> {
    let mut out = Vec::new();
    for paragraph in text.split('\n') {
        if width <= 0.0 || measure(paragraph, font, bold, italic, size) <= width {
            out.push(paragraph.to_string());
            continue;
        }
        let mut line = String::new();
        for word in paragraph.split(' ') {
            let candidate = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
            if measure(&candidate, font, bold, italic, size) <= width || line.is_empty() {
                line = candidate;
            } else {
                out.push(std::mem::take(&mut line));
                line = word.to_string();
            }
        }
        out.push(line);
    }
    if out.is_empty() {
        out.push(String::new());
    }
    out
}

#[derive(Clone, Debug, PartialEq)]
pub enum ExistingKind {
    Text { text: String, size: f32, font_name: String, bold: bool, italic: bool, serif: bool, mono: bool, color: [u8; 3] },
    Image { width: u32, height: u32 },
}

#[derive(Clone, Debug, PartialEq)]
pub struct ExistingObject {
    pub index: usize,
    pub kind: ExistingKind,
    pub rect: [f32; 4],
}

#[derive(Clone, Debug, PartialEq)]
pub struct TextChange {
    pub text: String,
    pub size: f32,
    pub color: [u8; 3],
    pub bold: bool,
    pub italic: bool,
}

/// An edit to an object that already exists in the PDF.
#[derive(Clone, Debug, PartialEq)]
pub struct ObjEdit {
    pub index: usize,
    pub dx: f32,
    pub dy: f32,
    /// Scale for images (1.0 = unchanged), anchored at the top-left corner.
    pub scale: f32,
    pub deleted: bool,
    pub text: Option<TextChange>,
}

impl ObjEdit {
    pub fn new(index: usize) -> Self {
        ObjEdit { index, dx: 0.0, dy: 0.0, scale: 1.0, deleted: false, text: None }
    }
    pub fn is_noop(&self) -> bool {
        !self.deleted && self.text.is_none() && self.dx.abs() < 0.01 && self.dy.abs() < 0.01 && (self.scale - 1.0).abs() < 0.001
    }
}

fn clean_font(name: &str) -> String {
    name.split('+').next_back().unwrap_or(name).to_string()
}

/// Lists selectable text and image objects on a page (top-level and inside forms are not mixed: only
/// top-level objects can be edited in place).
pub fn extract_objects(page: &PdfPage) -> Vec<ExistingObject> {
    let frame = PageFrame::of(page);
    let mut out = Vec::new();
    for (index, object) in page.objects().iter().enumerate() {
        let Ok(bounds) = object.bounds() else { continue };
        let rect = frame.rect_to_display(&bounds.to_rect());
        if rect[2] <= 0.0 || rect[3] <= 0.0 {
            continue;
        }
        match &object {
            PdfPageObject::Text(text) => {
                let content = text.text();
                if content.trim().is_empty() {
                    continue;
                }
                let font = text.font();
                let name = clean_font(&font.name());
                let lower = name.to_lowercase();
                let bold = lower.contains("bold")
                    || lower.contains("black")
                    || lower.contains("heavy")
                    || font.weight().map(|w| matches!(w, PdfFontWeight::Weight600 | PdfFontWeight::Weight700Bold | PdfFontWeight::Weight800 | PdfFontWeight::Weight900)).unwrap_or(false);
                let italic = lower.contains("italic") || lower.contains("oblique") || font.is_italic();
                let mono = font.is_fixed_pitch() || lower.contains("courier") || lower.contains("mono");
                let serif = !mono
                    && (font.is_serif()
                        || lower.contains("times")
                        || lower.contains("serif") && !lower.contains("sans")
                        || lower.contains("georgia")
                        || lower.contains("cambria")
                        || lower.contains("garamond"));
                let color = object.fill_color().map(|c| [c.red(), c.green(), c.blue()]).unwrap_or([0, 0, 0]);
                out.push(ExistingObject { index, kind: ExistingKind::Text { text: content, size: text.scaled_font_size().value, font_name: name, bold, italic, serif, mono, color }, rect });
            }
            PdfPageObject::Image(image) => {
                let (w, h) = (image.width().unwrap_or(0) as u32, image.height().unwrap_or(0) as u32);
                out.push(ExistingObject { index, kind: ExistingKind::Image { width: w, height: h }, rect });
            }
            _ => {}
        }
    }
    out
}

struct FontCache {
    tokens: HashMap<(FontChoice, bool, bool, bool), PdfFontToken>,
}

impl FontCache {
    /// Standard-14 fonts for WinAnsi text (no embedding needed), bundled TrueType otherwise.
    fn token(&mut self, doc: &mut PdfDocument, font: FontChoice, bold: bool, italic: bool, text: &str) -> Result<PdfFontToken> {
        let unicode = !is_win_ansi(text);
        let key = (font, bold, italic, unicode);
        if let Some(token) = self.tokens.get(&key) {
            return Ok(*token);
        }
        let fonts = doc.fonts_mut();
        let token = if !unicode {
            match (font, bold, italic) {
                (FontChoice::Sans, false, false) => fonts.helvetica(),
                (FontChoice::Sans, true, false) => fonts.helvetica_bold(),
                (FontChoice::Sans, false, true) => fonts.helvetica_oblique(),
                (FontChoice::Sans, true, true) => fonts.helvetica_bold_oblique(),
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

/// Applies edits of existing objects on one page. Deletions are applied last, highest index first, so
/// object indexes stay valid throughout.
pub fn apply_edits(doc: &mut PdfDocument<'static>, page_index: usize, edits: &[ObjEdit], fonts_cache: &mut HashMap<(FontChoice, bool, bool, bool), PdfFontToken>) -> Result<()> {
    if edits.iter().all(|e| e.is_noop()) {
        return Ok(());
    }
    let mut cache = FontCache { tokens: std::mem::take(fonts_cache) };
    let mut page = doc.pages().get(page_index as PdfPageIndex).map_err(|e| anyhow!("{e:?}"))?;
    page.set_content_regeneration_strategy(PdfPageContentRegenerationStrategy::Manual);
    let frame = PageFrame::of(&page);
    let mut to_remove: Vec<usize> = Vec::new();
    let mut replacements: Vec<(usize, String, FontChoice, bool, bool, f32, PdfMatrix, [u8; 3])> = Vec::new();
    for edit in edits {
        if edit.deleted {
            to_remove.push(edit.index);
            continue;
        }
        let Ok(mut object) = page.objects().get(edit.index) else { continue };
        if edit.dx.abs() > 0.001 || edit.dy.abs() > 0.001 {
            let (x0, y0) = frame.to_user(0.0, 0.0);
            let (x1, y1) = frame.to_user(edit.dx, edit.dy);
            object.translate(PdfPoints::new(x1 - x0), PdfPoints::new(y1 - y0)).map_err(|e| anyhow!("{e:?}"))?;
        }
        if (edit.scale - 1.0).abs() > 0.001 {
            if let Ok(bounds) = object.bounds() {
                // Scale around the display top-left corner of the object.
                let r = frame.rect_to_display(&bounds.to_rect());
                let (ax, ay) = frame.to_user(r[0], r[1]);
                let s = edit.scale;
                // Concatenated after the current matrix: scale about (ax, ay).
                object.apply_matrix(PdfMatrix::new(s, 0.0, 0.0, s, ax * (1.0 - s), ay * (1.0 - s))).map_err(|e| anyhow!("{e:?}"))?;
            }
        }
        if let Some(change) = &edit.text {
            let Some(text_object) = object.as_text_object_mut() else { continue };
            let original = text_object.text();
            let font = text_object.font();
            let name = clean_font(&font.name()).to_lowercase();
            let was_bold = name.contains("bold")
                || font.weight().map(|w| matches!(w, PdfFontWeight::Weight600 | PdfFontWeight::Weight700Bold | PdfFontWeight::Weight800 | PdfFontWeight::Weight900)).unwrap_or(false);
            let was_italic = name.contains("italic") || name.contains("oblique") || font.is_italic();
            let choice = if font.is_fixed_pitch() || name.contains("courier") || name.contains("mono") {
                FontChoice::Mono
            } else if font.is_serif() || name.contains("times") || name.contains("georgia") || name.contains("cambria") || name.contains("garamond") {
                FontChoice::Serif
            } else {
                FontChoice::Sans
            };
            drop(font);
            let scaled = text_object.scaled_font_size().value.max(0.1);
            let unscaled = text_object.unscaled_font_size().value.max(0.1);
            let ratio = scaled / unscaled;
            let style_same = change.bold == was_bold && change.italic == was_italic;
            // Keep the document's own font when every character already exists in this object (so its
            // embedded subset has the glyphs) and the style did not change; verify by reading it back.
            let mut in_place = false;
            if style_same && change.text.chars().all(|c| c == ' ' || original.contains(c)) {
                if text_object.set_text(&change.text).is_ok() && text_object.text() == change.text {
                    in_place = true;
                    if (change.size - scaled).abs() > 0.05 {
                        let _ = text_object.set_unscaled_font_size(PdfPoints::new(change.size / ratio));
                    }
                    let _ = object.set_fill_color(color(change.color, 1.0));
                } else {
                    let _ = object.as_text_object_mut().map(|t| t.set_text(&original));
                }
            }
            if !in_place {
                let matrix = object.matrix().map_err(|e| anyhow!("{e:?}"))?;
                replacements.push((edit.index, change.text.clone(), choice, change.bold, change.italic, change.size / ratio, matrix, change.color));
            }
        }
    }
    // Replacement text objects use a standard/bundled font of the same family, keeping position and transform.
    // The same page handle is kept throughout: re-loading the page would discard un-generated changes.
    for (index, text, choice, bold, italic, size, matrix, rgb) in &replacements {
        let token = cache.token(doc, *choice, *bold, *italic, text)?;
        let mut object = PdfPageTextObject::new(doc, text, token, PdfPoints::new(*size)).map_err(|e| anyhow!("{e:?}"))?;
        object.set_fill_color(color(*rgb, 1.0)).map_err(|e| anyhow!("{e:?}"))?;
        object.apply_matrix(*matrix).map_err(|e| anyhow!("{e:?}"))?;
        page.objects_mut().add_text_object(object).map_err(|e| anyhow!("{e:?}"))?;
        to_remove.push(*index);
    }
    to_remove.sort_unstable();
    to_remove.dedup();
    for index in to_remove.into_iter().rev() {
        let _ = page.objects_mut().remove_object_at_index(index);
    }
    page.regenerate_content().map_err(|e| anyhow!("{e:?}"))?;
    *fonts_cache = cache.tokens;
    Ok(())
}

/// Writes new items onto a page as native PDF objects.
pub fn apply_items(doc: &mut PdfDocument<'static>, page_index: usize, items: &[Item], fonts_cache: &mut HashMap<(FontChoice, bool, bool, bool), PdfFontToken>) -> Result<()> {
    if items.is_empty() {
        return Ok(());
    }
    let mut cache = FontCache { tokens: std::mem::take(fonts_cache) };
    let frame = {
        let page = doc.pages().get(page_index as PdfPageIndex).map_err(|e| anyhow!("{e:?}"))?;
        PageFrame::of(&page)
    };
    // Resolve fonts first (needs &mut doc), then add objects.
    let mut tokens = HashMap::new();
    for item in items.iter().filter(|i| i.kind.has_text()) {
        let (font, bold) = match item.kind {
            ItemKind::Stamp => (FontChoice::Sans, true),
            ItemKind::Note => (FontChoice::Sans, false),
            _ => (item.font, item.bold),
        };
        let italic = item.kind == ItemKind::Text && item.italic;
        let token = cache.token(doc, font, bold, italic, &item.text)?;
        tokens.insert(item.id, (token, font, bold, italic));
    }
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
                let (token, ..) = tokens[&item.id];
                for (i, line) in item.lines().iter().enumerate() {
                    if line.is_empty() {
                        continue;
                    }
                    let mut object = PdfPageTextObject::new(doc, line, token, PdfPoints::new(item.size)).map_err(|e| anyhow!("{e:?}"))?;
                    object.set_fill_color(stroke).map_err(|e| anyhow!("{e:?}"))?;
                    let baseline = item.y + item.size * (0.88 + i as f32 * LINE_HEIGHT);
                    object.apply_matrix(frame.placement(item.x, baseline, 0.0, 1.0, 1.0)).map_err(|e| anyhow!("{e:?}"))?;
                    page.objects_mut().add_text_object(object).map_err(|e| anyhow!("{e:?}"))?;
                }
            }
            ItemKind::Image | ItemKind::Signature => {
                let Some(image) = &item.image else { continue };
                let mut object = if image.jpeg {
                    PdfPageImageObject::new_from_jpeg_reader(doc, Cursor::new(image.bytes.clone())).map_err(|e| anyhow!("{e:?}"))?
                } else {
                    let decoded = image::load_from_memory(&image.bytes).map_err(|e| anyhow!("{e}"))?;
                    PdfPageImageObject::new(doc, &decoded).map_err(|e| anyhow!("{e:?}"))?
                };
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
                let (token, font, bold, italic) = tokens[&item.id];
                let lines = item.lines();
                let text_color = if item.kind == ItemKind::Note { color([0x55, 0x46, 0x1a], 1.0) } else { stroke };
                let block = lines.len() as f32 * item.size * LINE_HEIGHT;
                for (i, line) in lines.iter().enumerate() {
                    if line.is_empty() {
                        continue;
                    }
                    let lw = measure(line, font, bold, italic, item.size);
                    let x = if item.kind == ItemKind::Stamp { item.x + (item.w - lw) / 2.0 } else { item.x + 6.0 };
                    let top = if item.kind == ItemKind::Stamp { item.y + (item.h - block) / 2.0 } else { item.y + 5.0 };
                    let baseline = top + item.size * (0.88 + i as f32 * LINE_HEIGHT);
                    let mut object = PdfPageTextObject::new(doc, line, token, PdfPoints::new(item.size)).map_err(|e| anyhow!("{e:?}"))?;
                    object.set_fill_color(text_color).map_err(|e| anyhow!("{e:?}"))?;
                    object.apply_matrix(frame.placement(x, baseline, 0.0, 1.0, 1.0)).map_err(|e| anyhow!("{e:?}"))?;
                    page.objects_mut().add_text_object(object).map_err(|e| anyhow!("{e:?}"))?;
                }
            }
        }
    }
    page.regenerate_content().map_err(|e| anyhow!("{e:?}"))?;
    *fonts_cache = cache.tokens;
    Ok(())
}

/// Renders one page with existing-object edits applied (new items are drawn by the UI on top).
pub fn render_edited(bytes: &[u8], password: Option<&str>, page_index: usize, edits: &[ObjEdit], scale: f32) -> Result<image::RgbaImage> {
    let mut doc = crate::engine::load(bytes, password)?;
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
        let lines = wrap_text("The quick brown fox jumps over the lazy dog", FontChoice::Sans, false, false, 12.0, 100.0);
        assert!(lines.len() > 1);
        for l in &lines {
            assert!(measure(l, FontChoice::Sans, false, false, 12.0) <= 100.0 || !l.contains(' '));
        }
    }
}
