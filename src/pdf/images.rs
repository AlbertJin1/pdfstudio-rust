//! Exporting PDF pages as PNG or JPEG images.

use std::path::{Path, PathBuf};

use anyhow::{Result, anyhow};
use image::{DynamicImage, ImageFormat, RgbaImage};
use pdfium_render::prelude::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize, Default)]
pub enum ImageFormatChoice {
    #[default]
    Png,
    Jpeg,
}

impl ImageFormatChoice {
    pub fn ext(self) -> &'static str {
        match self {
            ImageFormatChoice::Png => "png",
            ImageFormatChoice::Jpeg => "jpg",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            ImageFormatChoice::Png => "PNG",
            ImageFormatChoice::Jpeg => "JPG",
        }
    }
}

pub const DPI_OPTIONS: [(u32, &str, &str); 4] = [(96, "Web", "Smallest files"), (150, "Standard", "Sharp on screen"), (200, "High", "Crisp detail"), (300, "Print", "Largest files")];

pub fn encode(image: &RgbaImage, format: ImageFormatChoice, quality: u8) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    match format {
        ImageFormatChoice::Png => {
            let rgb = DynamicImage::ImageRgba8(image.clone()).to_rgb8();
            rgb.write_to(&mut std::io::Cursor::new(&mut out), ImageFormat::Png)?;
        }
        ImageFormatChoice::Jpeg => {
            let rgb = DynamicImage::ImageRgba8(image.clone()).to_rgb8();
            let mut encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, quality.clamp(10, 100));
            encoder.encode_image(&rgb)?;
        }
    }
    Ok(out)
}

/// Renders the chosen pages (zero-based) into `folder`, named `<base>-page-NNN.<ext>`.
pub fn export_pages(
    bytes: &[u8],
    password: Option<&str>,
    pages: &[usize],
    dpi: u32,
    format: ImageFormatChoice,
    quality: u8,
    base: &str,
    folder: &Path,
    mut progress: impl FnMut(usize, usize),
) -> Result<Vec<PathBuf>> {
    let doc = crate::engine::load(bytes, password)?;
    let total = doc.pages().len() as usize;
    std::fs::create_dir_all(folder).map_err(|e| anyhow!("Could not create {}: {e}", folder.display()))?;
    let width = total.to_string().len().max(3);
    let mut written = Vec::new();
    for (n, index) in pages.iter().enumerate() {
        progress(n, pages.len());
        let page = doc.pages().get(*index as PdfPageIndex).map_err(|e| anyhow!("page {}: {e:?}", index + 1))?;
        let scale = dpi as f32 / 72.0;
        let rendered = super::render::render_page_scaled(&page, scale, 0)?;
        let encoded = encode(&rendered, format, quality)?;
        let name = format!("{base}-page-{:0width$}.{}", index + 1, format.ext());
        let path = crate::util::unique_path(folder, &name);
        std::fs::write(&path, encoded).map_err(|e| anyhow!("Could not write {}: {e}", path.display()))?;
        written.push(path);
    }
    progress(pages.len(), pages.len());
    Ok(written)
}
