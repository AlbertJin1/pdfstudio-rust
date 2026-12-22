//! Builds a single PDF from the page workspace: page order, rotation, image and blank pages, workspace
//! overlays, paper-size fitting, diagonal watermarks and page numbers.

use std::collections::HashMap;
use std::io::Cursor;

use anyhow::{Context, Result, anyhow};
use pdfium_render::prelude::*;

use super::geometry::{PageFrame, is_win_ansi, text_width};
use crate::workspace::{Page, PageContent, PageOverlay, Source, SourceKind};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum PaperSize {
    #[default]
    Original,
    A4,
    Letter,
    Legal,
    Folio,
    A3,
    A5,
}

impl PaperSize {
    pub const ALL: [PaperSize; 7] = [PaperSize::Original, PaperSize::A4, PaperSize::Letter, PaperSize::Legal, PaperSize::Folio, PaperSize::A3, PaperSize::A5];

    pub fn label(self) -> &'static str {
        match self {
            PaperSize::Original => "Keep each page's current size",
            PaperSize::A4 => "Fit all pages to A4",
            PaperSize::Letter => "Fit all pages to US Letter",
            PaperSize::Legal => "Fit all pages to US Legal",
            PaperSize::Folio => "Fit all pages to Folio (8.5 × 13 in)",
            PaperSize::A3 => "Fit all pages to A3",
            PaperSize::A5 => "Fit all pages to A5",
        }
    }

    /// Portrait size in points.
    pub fn points(self) -> Option<(f32, f32)> {
        match self {
            PaperSize::Original => None,
            PaperSize::A4 => Some((595.28, 841.89)),
            PaperSize::Letter => Some((612.0, 792.0)),
            PaperSize::Legal => Some((612.0, 1008.0)),
            PaperSize::Folio => Some((612.0, 936.0)),
            PaperSize::A3 => Some((841.89, 1190.55)),
            PaperSize::A5 => Some((419.53, 595.28)),
        }
    }
}

#[derive(Clone, Debug)]
pub struct ComposeOptions {
    pub page_numbers: bool,
    pub watermark: String,
    pub watermark_opacity: f32,
    pub watermark_angle: f32,
    pub watermark_color: [u8; 3],
    pub paper: PaperSize,
}

impl Default for ComposeOptions {
    fn default() -> Self {
        Self { page_numbers: false, watermark: String::new(), watermark_opacity: 0.32, watermark_angle: 35.0, watermark_color: [0x62, 0x6b, 0x7c], paper: PaperSize::Original }
    }
}

/// Composes the workspace pages into a new PDF and returns its bytes (metadata is applied later by `secure::finalize`).
pub fn compose(pages: &[Page], sources: &[Source], options: &ComposeOptions, mut progress: impl FnMut(usize, usize)) -> Result<Vec<u8>> {
    if pages.is_empty() {
        return Err(anyhow!("There are no pages to export."));
    }
    let pdfium = crate::engine::pdfium()?;
    let mut doc = pdfium.create_new_pdf().map_err(|e| anyhow!("{e:?}"))?;
    let mut loaded: HashMap<u64, PdfDocument<'static>> = HashMap::new();
    let by_id: HashMap<u64, &Source> = sources.iter().map(|s| (s.id, s)).collect();

    for (i, page) in pages.iter().enumerate() {
        progress(i, pages.len());
        let dest = i as PdfPageIndex;
        match &page.content {
            PageContent::Source { source_id, index } => {
                let source = by_id.get(source_id).ok_or_else(|| anyhow!("A page refers to a file that is no longer open."))?;
                match source.kind {
                    SourceKind::Pdf => {
                        if !loaded.contains_key(source_id) {
                            let src = crate::engine::load(&source.bytes, source.password.as_deref()).with_context(|| format!("opening {}", source.name))?;
                            loaded.insert(*source_id, src);
                        }
                        let src = &loaded[source_id];
                        doc.pages_mut().copy_page_from_document(src, *index as PdfPageIndex, dest).map_err(|e| anyhow!("copying page {} of {}: {e:?}", index + 1, source.name))?;
                        let base = source.rotations.get(*index).copied().unwrap_or(0);
                        let mut new_page = doc.pages().get(dest).map_err(|e| anyhow!("{e:?}"))?;
                        new_page.set_rotation(rotation_of(base + page.rotation));
                    }
                    SourceKind::Image { width, height, jpeg } => {
                        let (pw, ph) = crate::workspace::image_page_size(width, height);
                        let mut new_page = doc.pages_mut().create_page_at_index(PdfPagePaperSize::from_points(PdfPoints::new(pw), PdfPoints::new(ph)), dest).map_err(|e| anyhow!("{e:?}"))?;
                        let mut object = if jpeg && is_baseline_rgb_jpeg(&source.bytes) {
                            PdfPageImageObject::new_from_jpeg_reader(&doc, Cursor::new(source.bytes.as_ref().clone())).map_err(|e| anyhow!("{e:?}"))?
                        } else {
                            let decoded = image::load_from_memory(&source.bytes).with_context(|| format!("decoding {}", source.name))?;
                            let flat = super::render::flatten_alpha(decoded);
                            PdfPageImageObject::new(&doc, &flat).map_err(|e| anyhow!("{e:?}"))?
                        };
                        object.scale(pw, ph).map_err(|e| anyhow!("{e:?}"))?;
                        new_page.objects_mut().add_image_object(object).map_err(|e| anyhow!("{e:?}"))?;
                        new_page.set_rotation(rotation_of(page.rotation));
                    }
                }
            }
            PageContent::Blank { width, height } => {
                let mut new_page = doc.pages_mut().create_page_at_index(PdfPagePaperSize::from_points(PdfPoints::new(*width), PdfPoints::new(*height)), dest).map_err(|e| anyhow!("{e:?}"))?;
                new_page.set_rotation(rotation_of(page.rotation));
            }
        }
        if !page.overlays.is_empty() {
            let all_text: String = page.overlays.iter().map(|o| if let PageOverlay::Text { text, .. } = o { text.as_str() } else { "" }).collect();
            let font = font_token(&mut doc, &all_text, false)?;
            let mut target = doc.pages().get(dest).map_err(|e| anyhow!("{e:?}"))?;
            apply_overlays(&doc, &mut target, &page.overlays, font)?;
        }
    }
    drop(loaded);

    // Fit to a standard paper size.
    let mut doc = if let Some((pw, ph)) = options.paper.points() { fit_to_paper(pdfium, &doc, pw, ph)? } else { doc };

    let need_marks = options.page_numbers || !options.watermark.trim().is_empty();
    if need_marks {
        let total = doc.pages().len();
        let watermark = options.watermark.trim().to_uppercase();
        let wm_font = font_token(&mut doc, &watermark, true)?;
        let num_font = doc.fonts_mut().helvetica();
        for i in 0..total {
            let mut page = doc.pages().get(i).map_err(|e| anyhow!("{e:?}"))?;
            let frame = PageFrame::of(&page);
            let (dw, dh) = frame.display_size();
            if !watermark.is_empty() {
                let angle = options.watermark_angle;
                let diag = (dw * dw + dh * dh).sqrt();
                let unit = text_width(&watermark, 1.0, true).max(0.1);
                let size = (diag * 0.62 / unit).min(dw.min(dh) * 0.2).clamp(14.0, 140.0);
                let tw = unit * size;
                let ch = size * 0.72;
                let a = angle.to_radians();
                let (cx, cy) = (dw / 2.0, dh / 2.0);
                let ox = cx - a.cos() * tw / 2.0 + a.sin() * ch / 2.0;
                let oy = cy + a.sin() * tw / 2.0 + a.cos() * ch / 2.0;
                let mut text = PdfPageTextObject::new(&doc, &watermark, wm_font, PdfPoints::new(size)).map_err(|e| anyhow!("{e:?}"))?;
                let [r, g, b] = options.watermark_color;
                text.set_fill_color(PdfColor::new(r, g, b, (options.watermark_opacity.clamp(0.05, 1.0) * 255.0) as u8)).map_err(|e| anyhow!("{e:?}"))?;
                text.apply_matrix(frame.placement(ox, oy, angle, 1.0, 1.0)).map_err(|e| anyhow!("{e:?}"))?;
                page.objects_mut().add_text_object(text).map_err(|e| anyhow!("{e:?}"))?;
            }
            if options.page_numbers {
                let label = format!("{}", i + 1);
                let size = 9.0;
                let tw = text_width(&label, size, false);
                let mut text = PdfPageTextObject::new(&doc, &label, num_font, PdfPoints::new(size)).map_err(|e| anyhow!("{e:?}"))?;
                text.set_fill_color(PdfColor::new(70, 74, 84, 255)).map_err(|e| anyhow!("{e:?}"))?;
                text.apply_matrix(frame.placement(dw / 2.0 - tw / 2.0, dh - 18.0, 0.0, 1.0, 1.0)).map_err(|e| anyhow!("{e:?}"))?;
                page.objects_mut().add_text_object(text).map_err(|e| anyhow!("{e:?}"))?;
            }
        }
    }
    progress(pages.len(), pages.len());
    doc.save_to_bytes().map_err(|e| anyhow!("saving PDF: {e:?}"))
}

pub fn rotation_of(degrees: i32) -> PdfPageRenderRotation {
    match degrees.rem_euclid(360) {
        90 => PdfPageRenderRotation::Degrees90,
        180 => PdfPageRenderRotation::Degrees180,
        270 => PdfPageRenderRotation::Degrees270,
        _ => PdfPageRenderRotation::None,
    }
}

/// Built-in Helvetica for WinAnsi text, otherwise the bundled Unicode font.
pub fn font_token(doc: &mut PdfDocument, text: &str, bold: bool) -> Result<PdfFontToken> {
    if is_win_ansi(text) {
        Ok(if bold { doc.fonts_mut().helvetica_bold() } else { doc.fonts_mut().helvetica() })
    } else {
        let bytes = if bold { crate::fonts::SANS_BOLD } else { crate::fonts::SANS_REGULAR };
        doc.fonts_mut().load_true_type_from_bytes(bytes, true).map_err(|e| anyhow!("{e:?}"))
    }
}

fn apply_overlays<'a>(doc: &PdfDocument<'a>, page: &mut PdfPage<'a>, overlays: &[PageOverlay], font: PdfFontToken) -> Result<()> {
    let frame = PageFrame::of(page);
    let (dw, dh) = frame.display_size();
    for overlay in overlays {
        match overlay {
            PageOverlay::Rect { x, y, w, h, color } => {
                let (rw, rh) = (w / 100.0 * dw, h / 100.0 * dh);
                let (rx, ry) = (x / 100.0 * dw, y / 100.0 * dh);
                let [r, g, b] = *color;
                let mut path = PdfPagePathObject::new_rect(doc, PdfRect::new_from_values(0.0, 0.0, rh, rw), None, None, Some(PdfColor::new(r, g, b, 255))).map_err(|e| anyhow!("{e:?}"))?;
                path.apply_matrix(frame.placement(rx, ry + rh, 0.0, 1.0, 1.0)).map_err(|e| anyhow!("{e:?}"))?;
                page.objects_mut().add_path_object(path).map_err(|e| anyhow!("{e:?}"))?;
            }
            PageOverlay::Text { text, x, y, size, color } => {
                let [r, g, b] = *color;
                let (tx, ty) = (x / 100.0 * dw, y / 100.0 * dh);
                for (line_index, line) in text.lines().enumerate() {
                    let mut object = PdfPageTextObject::new(doc, line, font, PdfPoints::new(*size)).map_err(|e| anyhow!("{e:?}"))?;
                    object.set_fill_color(PdfColor::new(r, g, b, 255)).map_err(|e| anyhow!("{e:?}"))?;
                    let baseline = ty + size * (line_index as f32 * 1.2 + 0.85);
                    object.apply_matrix(frame.placement(tx, baseline, 0.0, 1.0, 1.0)).map_err(|e| anyhow!("{e:?}"))?;
                    page.objects_mut().add_text_object(object).map_err(|e| anyhow!("{e:?}"))?;
                }
            }
        }
    }
    Ok(())
}

/// Scales every page uniformly onto a standard paper size (portrait or landscape to match the page), centred.
/// Each source page becomes a form XObject so text and vectors stay native.
fn fit_to_paper(pdfium: &'static Pdfium, doc: &PdfDocument<'static>, pw: f32, ph: f32) -> Result<PdfDocument<'static>> {
    let mut out = pdfium.create_new_pdf().map_err(|e| anyhow!("{e:?}"))?;
    for i in 0..doc.pages().len() {
        let page = doc.pages().get(i).map_err(|e| anyhow!("{e:?}"))?;
        let frame = PageFrame::of(&page);
        let (dw, dh) = frame.display_size();
        let (tw, th) = if dw > dh { (ph, pw) } else { (pw, ph) };
        let scale = (tw / dw).min(th / dh);
        let (ox, oy) = ((tw - dw * scale) / 2.0, (th - dh * scale) / 2.0);
        // FPDF_NewXObjectFromPage already applies the page's /Rotate and crop origin: the form draws the page
        // upright in a (0,0)-(display width, display height) space, so only scale and centre it.
        let matrix = PdfMatrix::new(scale, 0.0, 0.0, scale, ox, oy);
        // pdfium-render ties the lifetime of `out` to the borrow of `page` here; the lifetime parameter only
        // marks the library binding (which is 'static), so narrowing it for this call is sound.
        let out_short: &mut PdfDocument<'_> = unsafe { &mut *(&mut out as *mut PdfDocument<'static> as *mut PdfDocument<'_>) };
        let mut form = page.objects().copy_into_x_object_form_object(out_short).map_err(|e| anyhow!("fitting page {} to paper: {e:?}", i + 1))?;
        form.apply_matrix(matrix).map_err(|e| anyhow!("{e:?}"))?;
        let index = out.pages().len();
        let mut target = out.pages_mut().create_page_at_index(PdfPagePaperSize::from_points(PdfPoints::new(tw), PdfPoints::new(th)), index).map_err(|e| anyhow!("{e:?}"))?;
        target.objects_mut().add_object(form).map_err(|e| anyhow!("{e:?}"))?;
    }
    Ok(out)
}

/// pdfium's inline JPEG loader handles baseline/progressive RGB and grayscale JPEGs; CMYK JPEGs are re-encoded.
fn is_baseline_rgb_jpeg(bytes: &[u8]) -> bool {
    // Look for the SOF marker's component count (3 = YCbCr/RGB, 1 = gray).
    let mut i = 2;
    while i + 9 < bytes.len() {
        if bytes[i] != 0xFF {
            i += 1;
            continue;
        }
        let marker = bytes[i + 1];
        if (0xC0..=0xC2).contains(&marker) {
            let components = bytes[i + 9];
            return components == 3 || components == 1;
        }
        if marker == 0xD8 || marker == 0x01 || (0xD0..=0xD7).contains(&marker) {
            i += 2;
            continue;
        }
        let len = ((bytes[i + 2] as usize) << 8) | bytes[i + 3] as usize;
        i += 2 + len;
    }
    false
}
