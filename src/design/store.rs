//! Design files (`.psdesign`): a ZIP with the design, its pictures and a small preview.

use std::io::{Cursor, Read, Seek, Write};
use std::path::Path;
use std::sync::{Arc, OnceLock};

use anyhow::{Context, Result, bail};
use image::{DynamicImage, GenericImageView, ImageFormat};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::{Asset, Design};

pub const EXT: &str = "psdesign";
const LARGEST: u32 = 5000;

/// Checks a picture and gives it a name that depends on its content only.
pub fn asset(bytes: &[u8], file: &str) -> Result<(String, Asset)> {
    let decoded = crate::imaging::decode(bytes, file)?;
    let decoded = crate::imaging::limit_side(decoded, LARGEST);
    // Photos stay exactly as they are when nothing had to be turned, converted or made smaller.
    let as_is = |format: ImageFormat| image::guess_format(bytes).ok() == Some(format) && image::load_from_memory(bytes).is_ok_and(|raw| raw.dimensions() == decoded.dimensions() && raw.as_bytes() == decoded.as_bytes());
    let photo = decoded.color() == image::ColorType::Rgb8;
    let (bytes, ext) = if photo && as_is(ImageFormat::Jpeg) {
        (bytes.to_vec(), "jpg")
    } else if as_is(ImageFormat::Png) {
        (bytes.to_vec(), "png")
    } else {
        let mut out = Vec::new();
        if image::guess_format(bytes).is_ok_and(|f| f == ImageFormat::Jpeg) {
            image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 93).encode_image(&decoded.to_rgb8())?;
            (out, "jpg")
        } else {
            DynamicImage::ImageRgba8(decoded.to_rgba8()).write_to(&mut Cursor::new(&mut out), ImageFormat::Png)?;
            (out, "png")
        }
    };
    let name = format!("{}.{ext}", &hex::encode(Sha256::digest(&bytes))[..20]);
    let size = [decoded.width(), decoded.height()];
    Ok((name, Asset { bytes, size, levels: OnceLock::new() }))
}

#[derive(Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct About {
    pub name: String,
    pub slides: usize,
    pub size: [f32; 2],
}

/// Preview of the first slide.
pub fn preview(design: &Design, width: f32) -> Option<image::RgbaImage> {
    let slide = design.slides.first()?;
    let scale = width / design.size[0].max(design.size[1]);
    Some(super::render::slide(slide, &design.assets, design.size, scale, slide.fill == super::Fill::None).into_image())
}

pub fn write(design: &Design) -> Result<Vec<u8>> {
    write_without(design, &Default::default())
}

/// Leaves out pictures that are only sketches; they are painted when the file is read.
pub fn write_without(design: &Design, skip: &std::collections::HashSet<String>) -> Result<Vec<u8>> {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let packed = zip::write::SimpleFileOptions::default();
    let plain = packed.compression_method(zip::CompressionMethod::Stored);
    zip.start_file("about.json", packed)?;
    serde_json::to_writer(&mut zip, &About { name: design.name.clone(), slides: design.slides.len(), size: design.size })?;
    zip.start_file("design.json", packed)?;
    serde_json::to_writer(&mut zip, design)?;
    if let Some(preview) = preview(design, 480.0) {
        let mut png = Vec::new();
        preview.write_to(&mut Cursor::new(&mut png), ImageFormat::Png)?;
        zip.start_file("preview.png", plain)?;
        zip.write_all(&png)?;
    }
    for name in design.used().into_iter().filter(|n| !skip.contains(*n)) {
        if let Some(asset) = design.assets.get(name) {
            zip.start_file(format!("media/{name}"), plain)?;
            zip.write_all(&asset.bytes)?;
        }
    }
    Ok(zip.finish()?.into_inner())
}

/// Reads one part of a file, refusing sizes no real design has.
pub fn part<R: Read + Seek>(zip: &mut zip::ZipArchive<R>, name: &str) -> Result<Vec<u8>> {
    const MOST: u64 = 200 << 20;
    let file = zip.by_name(name)?;
    if file.size() > MOST {
        bail!("{name} is too large");
    }
    let mut out = Vec::new();
    file.take(MOST).read_to_end(&mut out)?;
    Ok(out)
}

pub fn read(bytes: &[u8]) -> Result<Design> {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).context("This is not a PDF Studio design")?;
    let mut design: Design = serde_json::from_slice(&part(&mut zip, "design.json").context("This is not a PDF Studio design")?).context("The design is damaged or was made by a newer version")?;
    if design.slides.is_empty() {
        design.slides.push(Default::default());
    }
    if !design.size.iter().all(|s| (16.0..=20000.0).contains(s)) || !(0.01..=10.0).contains(&design.pt) {
        bail!("The design has an impossible size");
    }
    let names: Vec<String> = design.used().into_iter().map(String::from).collect();
    for name in names {
        let Ok(bytes) = part(&mut zip, &format!("media/{name}")) else { continue };
        let Ok(size) = image::ImageReader::new(Cursor::new(&bytes)).with_guessed_format()?.into_dimensions() else { continue };
        design.assets.insert(name, Arc::new(Asset { bytes, size: [size.0, size.1], levels: OnceLock::new() }));
    }
    super::art::fill_missing(&mut design);
    Ok(design)
}

/// Name, number of slides and preview, without reading the rest.
pub fn peek(path: &Path) -> Result<(About, Option<image::RgbaImage>)> {
    let mut zip = zip::ZipArchive::new(std::io::BufReader::new(std::fs::File::open(path)?))?;
    let about = serde_json::from_slice(&part(&mut zip, "about.json")?)?;
    let preview = part(&mut zip, "preview.png").ok().and_then(|b| image::load_from_memory(&b).ok()).map(|i| i.to_rgba8());
    Ok((about, preview))
}
