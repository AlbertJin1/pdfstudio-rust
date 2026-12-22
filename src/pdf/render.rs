//! Rendering PDF pages to bitmaps.

use anyhow::{Result, anyhow};
use image::{DynamicImage, RgbaImage};
use pdfium_render::prelude::*;

/// Renders a page so its longest displayed side is `max_side` pixels (with optional extra clockwise rotation).
pub fn render_page_fit(page: &PdfPage, max_side: u32, extra_rotation: i32) -> Result<RgbaImage> {
    let (w, h) = (page.width().value.max(1.0), page.height().value.max(1.0));
    let scale = max_side as f32 / w.max(h);
    render_page_scaled(page, scale, extra_rotation)
}

/// Renders a page at `scale` pixels per point.
pub fn render_page_scaled(page: &PdfPage, scale: f32, extra_rotation: i32) -> Result<RgbaImage> {
    let (w, h) = (page.width().value.max(1.0), page.height().value.max(1.0));
    let px_w = ((w * scale).round() as i32).clamp(1, 16000);
    let px_h = ((h * scale).round() as i32).clamp(1, 16000);
    let config = PdfRenderConfig::new().set_target_size(px_w, px_h).render_form_data(true).render_annotations(true).set_clear_color(PdfColor::new(255, 255, 255, 255));
    let bitmap = page.render_with_config(&config).map_err(|e| anyhow!("render failed: {e:?}"))?;
    let image = bitmap.as_image().map_err(|e| anyhow!("render failed: {e:?}"))?.to_rgba8();
    Ok(rotate_image(image, extra_rotation))
}

pub fn rotate_image(image: RgbaImage, degrees: i32) -> RgbaImage {
    match degrees.rem_euclid(360) {
        90 => image::imageops::rotate90(&image),
        180 => image::imageops::rotate180(&image),
        270 => image::imageops::rotate270(&image),
        _ => image,
    }
}

/// Renders page `index` of a PDF held in memory.
pub fn render_bytes_page(bytes: &[u8], password: Option<&str>, index: usize, max_side: u32) -> Result<RgbaImage> {
    let doc = crate::engine::load(bytes, password)?;
    let page = doc.pages().get(index as PdfPageIndex).map_err(|e| anyhow!("page {}: {e:?}", index + 1))?;
    render_page_fit(&page, max_side, 0)
}

/// Thumbnail for a workspace page (PDF page, image page or blank page).
pub fn workspace_thumbnail(source: Option<&crate::workspace::Source>, content: &crate::workspace::PageContent, rotation: i32, max_side: u32) -> Result<RgbaImage> {
    use crate::workspace::{PageContent, SourceKind};
    let image = match (content, source) {
        (PageContent::Blank { width, height }, _) => {
            let scale = max_side as f32 / width.max(*height);
            RgbaImage::from_pixel(((width * scale) as u32).max(1), ((height * scale) as u32).max(1), image::Rgba([255, 255, 255, 255]))
        }
        (PageContent::Source { index, .. }, Some(source)) => match source.kind {
            SourceKind::Pdf => render_bytes_page(&source.bytes, source.password.as_deref(), *index, max_side)?,
            SourceKind::Image { .. } => {
                let decoded = image::load_from_memory(&source.bytes)?;
                flatten_alpha(decoded.thumbnail(max_side, max_side)).to_rgba8()
            }
        },
        _ => return Err(anyhow!("missing source")),
    };
    Ok(rotate_image(image, rotation))
}

/// Composites transparent pixels over white.
pub fn flatten_alpha(image: DynamicImage) -> DynamicImage {
    if !image.color().has_alpha() {
        return image;
    }
    let mut rgba = image.to_rgba8();
    for pixel in rgba.pixels_mut() {
        let a = pixel[3] as u32;
        if a < 255 {
            for c in 0..3 {
                pixel[c] = ((pixel[c] as u32 * a + 255 * (255 - a)) / 255) as u8;
            }
            pixel[3] = 255;
        }
    }
    DynamicImage::ImageRgb8(DynamicImage::ImageRgba8(rgba).to_rgb8())
}
