//! Image format conversion and the photo-editing pipeline.

use std::io::Cursor;

use ab_glyph::{Font, PxScale, ScaleFont};
use anyhow::{Result, anyhow};
use image::{DynamicImage, ImageDecoder, ImageReader, RgbaImage};

pub const INPUT_EXTENSIONS: [&str; 9] = ["png", "jpg", "jpeg", "webp", "bmp", "gif", "tif", "tiff", "ico"];

/// Decodes an image and applies its EXIF orientation (photos from phones are often stored sideways).
pub fn decode(bytes: &[u8], name: &str) -> Result<DynamicImage> {
    let ext = crate::util::extension(name);
    if matches!(ext.as_str(), "heic" | "heif" | "avif") {
        return Err(anyhow!("{name}: HEIC/HEIF photos are not supported yet. Export them as JPG from the Photos app first."));
    }
    let reader = ImageReader::new(Cursor::new(bytes)).with_guessed_format().map_err(|e| anyhow!("{name}: {e}"))?;
    let mut decoder = reader.into_decoder().map_err(|e| anyhow!("{name} is not a supported image ({e})."))?;
    let orientation = decoder.orientation().ok();
    let mut image = DynamicImage::from_decoder(decoder).map_err(|e| anyhow!("{name} could not be decoded: {e}"))?;
    if let Some(orientation) = orientation {
        image.apply_orientation(orientation);
    }
    if (image.width() as u64) * (image.height() as u64) > 120_000_000 {
        return Err(anyhow!("{name} is too large to process (over 120 megapixels)."));
    }
    Ok(image)
}

/// True when the file carries GPS location metadata.
pub fn has_location(bytes: &[u8]) -> bool {
    let mut cursor = Cursor::new(bytes);
    match exif::Reader::new().read_from_container(&mut cursor) {
        Ok(data) => data.fields().any(|f| f.ifd_num == exif::In::PRIMARY && matches!(f.tag, exif::Tag::GPSLatitude | exif::Tag::GPSLongitude)),
        Err(_) => false,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum OutFormat {
    #[default]
    Jpg,
    Png,
    Webp,
    Bmp,
}

impl OutFormat {
    pub const ALL: [OutFormat; 4] = [OutFormat::Jpg, OutFormat::Png, OutFormat::Webp, OutFormat::Bmp];
    pub fn label(self) -> &'static str {
        match self {
            OutFormat::Jpg => "JPG",
            OutFormat::Png => "PNG",
            OutFormat::Webp => "WebP",
            OutFormat::Bmp => "BMP",
        }
    }
    pub fn hint(self) -> &'static str {
        match self {
            OutFormat::Jpg => "Photos · smallest",
            OutFormat::Png => "Lossless · transparency",
            OutFormat::Webp => "Modern · lossless",
            OutFormat::Bmp => "Uncompressed",
        }
    }
    pub fn ext(self) -> &'static str {
        match self {
            OutFormat::Jpg => "jpg",
            OutFormat::Png => "png",
            OutFormat::Webp => "webp",
            OutFormat::Bmp => "bmp",
        }
    }
    pub fn from_ext(ext: &str) -> OutFormat {
        match ext {
            "png" => OutFormat::Png,
            "webp" => OutFormat::Webp,
            "bmp" => OutFormat::Bmp,
            _ => OutFormat::Jpg,
        }
    }
}

/// Encodes an image. JPEG/BMP have no alpha, so transparency is composited on white. Metadata is never written.
pub fn encode(image: &DynamicImage, format: OutFormat, quality: u8) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    match format {
        OutFormat::Jpg => {
            let rgb = crate::pdf::render::flatten_alpha(image.clone()).to_rgb8();
            image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, quality.clamp(10, 100)).encode_image(&rgb)?;
        }
        OutFormat::Png => {
            let encoder = image::codecs::png::PngEncoder::new_with_quality(&mut out, image::codecs::png::CompressionType::Best, image::codecs::png::FilterType::Adaptive);
            image.write_with_encoder(encoder)?;
        }
        OutFormat::Webp => {
            let rgba = image.to_rgba8();
            image::codecs::webp::WebPEncoder::new_lossless(&mut out).encode(&rgba, rgba.width(), rgba.height(), image::ExtendedColorType::Rgba8)?;
        }
        OutFormat::Bmp => {
            let rgb = crate::pdf::render::flatten_alpha(image.clone()).to_rgb8();
            rgb.write_to(&mut Cursor::new(&mut out), image::ImageFormat::Bmp)?;
        }
    }
    Ok(out)
}

pub fn limit_side(image: DynamicImage, max_side: u32) -> DynamicImage {
    if max_side == 0 || image.width().max(image.height()) <= max_side { image } else { image.resize(max_side, max_side, image::imageops::FilterType::Lanczos3) }
}

#[derive(Clone, Debug)]
pub struct ConvertOptions {
    pub format: OutFormat,
    pub max_side: u32,
    pub target_bytes: u64,
    pub quality: u8,
}

#[derive(Clone, Debug)]
pub struct Converted {
    pub bytes: Vec<u8>,
    pub width: u32,
    pub height: u32,
    pub quality: u8,
    pub met_target: bool,
}

/// Converts one image, shrinking quality and then dimensions until it fits `target_bytes` (when set).
pub fn convert(bytes: &[u8], name: &str, options: &ConvertOptions) -> Result<Converted> {
    let image = limit_side(decode(bytes, name)?, options.max_side);
    let mut quality = options.quality.clamp(30, 100);
    let mut current = image;
    let mut encoded = encode(&current, options.format, quality)?;
    if options.target_bytes == 0 || encoded.len() as u64 <= options.target_bytes {
        return Ok(Converted { width: current.width(), height: current.height(), bytes: encoded, quality, met_target: true });
    }
    for _ in 0..14 {
        if options.format == OutFormat::Jpg && quality > 45 {
            // Binary search the highest quality that fits at this size.
            let (mut lo, mut hi) = (40u8, quality);
            let mut best: Option<(u8, Vec<u8>)> = None;
            while lo <= hi {
                let mid = (lo + hi) / 2;
                let attempt = encode(&current, options.format, mid)?;
                if attempt.len() as u64 <= options.target_bytes {
                    best = Some((mid, attempt));
                    lo = mid + 1;
                } else {
                    if mid == 0 {
                        break;
                    }
                    hi = mid - 1;
                }
            }
            if let Some((q, data)) = best {
                return Ok(Converted { width: current.width(), height: current.height(), bytes: data, quality: q, met_target: true });
            }
            quality = 45;
            encoded = encode(&current, options.format, quality)?;
        }
        if encoded.len() as u64 <= options.target_bytes {
            break;
        }
        let ratio = (options.target_bytes as f64 / encoded.len() as f64).sqrt().clamp(0.5, 0.92);
        let (w, h) = (((current.width() as f64) * ratio) as u32, ((current.height() as f64) * ratio) as u32);
        if w < 16 || h < 16 {
            break;
        }
        current = current.resize_exact(w, h, image::imageops::FilterType::Lanczos3);
        encoded = encode(&current, options.format, quality)?;
    }
    let met = encoded.len() as u64 <= options.target_bytes;
    Ok(Converted { width: current.width(), height: current.height(), bytes: encoded, quality, met_target: met })
}

// ---------------------------------------------------------------------------------------------------------
// Photo editor

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum WatermarkPosition {
    TopLeft,
    TopRight,
    Center,
    BottomLeft,
    #[default]
    BottomRight,
}

impl WatermarkPosition {
    pub const ALL: [WatermarkPosition; 5] = [WatermarkPosition::TopLeft, WatermarkPosition::TopRight, WatermarkPosition::Center, WatermarkPosition::BottomLeft, WatermarkPosition::BottomRight];
    pub fn label(self) -> &'static str {
        match self {
            WatermarkPosition::TopLeft => "Top left",
            WatermarkPosition::TopRight => "Top right",
            WatermarkPosition::Center => "Center",
            WatermarkPosition::BottomLeft => "Bottom left",
            WatermarkPosition::BottomRight => "Bottom right",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum PhotoFormat {
    #[default]
    Source,
    Png,
    Jpg,
    Webp,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PhotoSettings {
    /// Normalized crop rectangle [x, y, w, h] in the un-rotated source image.
    pub crop: Option<[f32; 4]>,
    pub rotation: i32,
    pub flip_h: bool,
    pub flip_v: bool,
    pub max_width: u32,
    pub max_height: u32,
    pub brightness: f32,
    pub contrast: f32,
    pub saturation: f32,
    pub grayscale: bool,
    pub sepia: bool,
    pub blur: f32,
    pub watermark: String,
    pub watermark_position: WatermarkPosition,
    pub watermark_size: f32,
    pub watermark_opacity: f32,
    pub watermark_color: [u8; 3],
    pub format: PhotoFormat,
    pub quality: u8,
}

impl Default for PhotoSettings {
    fn default() -> Self {
        Self {
            crop: None,
            rotation: 0,
            flip_h: false,
            flip_v: false,
            max_width: 0,
            max_height: 0,
            brightness: 100.0,
            contrast: 100.0,
            saturation: 100.0,
            grayscale: false,
            sepia: false,
            blur: 0.0,
            watermark: String::new(),
            watermark_position: WatermarkPosition::BottomRight,
            watermark_size: 4.0,
            watermark_opacity: 70.0,
            watermark_color: [255, 255, 255],
            format: PhotoFormat::Source,
            quality: 92,
        }
    }
}

impl PhotoSettings {
    pub fn is_default(&self) -> bool {
        *self == PhotoSettings::default()
    }
}

/// Applies the photo settings. `preview_scale` < 1 renders a faster, smaller preview (watermark and blur scale with it).
pub fn render_photo(source: &DynamicImage, s: &PhotoSettings, preview_scale: f32) -> RgbaImage {
    let mut img = source.clone();
    if let Some([x, y, w, h]) = s.crop {
        let (sw, sh) = (img.width() as f32, img.height() as f32);
        let cx = (x * sw).floor().clamp(0.0, sw - 1.0) as u32;
        let cy = (y * sh).floor().clamp(0.0, sh - 1.0) as u32;
        let cw = (w * sw).round().clamp(1.0, sw - cx as f32) as u32;
        let ch = (h * sh).round().clamp(1.0, sh - cy as f32) as u32;
        img = img.crop_imm(cx, cy, cw, ch);
    }
    img = match s.rotation.rem_euclid(360) {
        90 => img.rotate90(),
        180 => img.rotate180(),
        270 => img.rotate270(),
        _ => img,
    };
    if s.flip_h {
        img = img.fliph();
    }
    if s.flip_v {
        img = img.flipv();
    }
    let (w, h) = (img.width() as f32, img.height() as f32);
    let mut scale = 1.0f32;
    if s.max_width > 0 {
        scale = scale.min(s.max_width as f32 / w);
    }
    if s.max_height > 0 {
        scale = scale.min(s.max_height as f32 / h);
    }
    let scale = scale * preview_scale;
    if (scale - 1.0).abs() > 0.001 {
        let nw = ((w * scale).round() as u32).clamp(1, 16384);
        let nh = ((h * scale).round() as u32).clamp(1, 16384);
        img = img.resize_exact(nw, nh, if preview_scale < 1.0 { image::imageops::FilterType::Triangle } else { image::imageops::FilterType::Lanczos3 });
    }
    let mut rgba = img.to_rgba8();
    apply_adjustments(&mut rgba, s);
    if s.blur > 0.0 {
        let sigma = (s.blur.min(8.0) * preview_scale.max(0.2)).max(0.3);
        rgba = image::imageops::blur(&rgba, sigma);
    }
    if !s.watermark.trim().is_empty() {
        draw_watermark(&mut rgba, s);
    }
    rgba
}

fn apply_adjustments(img: &mut RgbaImage, s: &PhotoSettings) {
    let b = (s.brightness.clamp(10.0, 250.0)) / 100.0;
    let c = (s.contrast.clamp(10.0, 250.0)) / 100.0;
    let sat = (s.saturation.clamp(0.0, 250.0)) / 100.0;
    if (b - 1.0).abs() < 1e-3 && (c - 1.0).abs() < 1e-3 && (sat - 1.0).abs() < 1e-3 && !s.grayscale && !s.sepia {
        return;
    }
    for p in img.pixels_mut() {
        let mut r = p[0] as f32 / 255.0;
        let mut g = p[1] as f32 / 255.0;
        let mut bl = p[2] as f32 / 255.0;
        // CSS filter order: brightness → contrast → saturate → grayscale → sepia.
        r *= b;
        g *= b;
        bl *= b;
        r = (r - 0.5) * c + 0.5;
        g = (g - 0.5) * c + 0.5;
        bl = (bl - 0.5) * c + 0.5;
        let lum = 0.2126 * r + 0.7152 * g + 0.0722 * bl;
        r = lum + (r - lum) * sat;
        g = lum + (g - lum) * sat;
        bl = lum + (bl - lum) * sat;
        if s.grayscale {
            let l = 0.2126 * r + 0.7152 * g + 0.0722 * bl;
            r = l;
            g = l;
            bl = l;
        }
        if s.sepia {
            let (sr, sg, sb) = (0.393 * r + 0.769 * g + 0.189 * bl, 0.349 * r + 0.686 * g + 0.168 * bl, 0.272 * r + 0.534 * g + 0.131 * bl);
            r = sr;
            g = sg;
            bl = sb;
        }
        p[0] = (r.clamp(0.0, 1.0) * 255.0).round() as u8;
        p[1] = (g.clamp(0.0, 1.0) * 255.0).round() as u8;
        p[2] = (bl.clamp(0.0, 1.0) * 255.0).round() as u8;
    }
}

fn draw_watermark(img: &mut RgbaImage, s: &PhotoSettings) {
    let font = crate::fonts::font_ref(false, true, false);
    let (w, h) = (img.width() as f32, img.height() as f32);
    let size = (w.min(h) * s.watermark_size.clamp(1.0, 15.0) / 100.0).max(10.0);
    let text: String = s.watermark.trim().chars().take(300).collect();
    let margin = (size * 0.7).max(10.0);
    let text_w = crate::fonts::measure(font, &text, size).min(w - margin * 2.0);
    let x = match s.watermark_position {
        WatermarkPosition::TopLeft | WatermarkPosition::BottomLeft => margin,
        WatermarkPosition::Center => (w - text_w) / 2.0,
        _ => w - margin - text_w,
    };
    let y_top = match s.watermark_position {
        WatermarkPosition::TopLeft | WatermarkPosition::TopRight => margin,
        WatermarkPosition::Center => (h - size) / 2.0,
        _ => h - margin - size,
    };
    let alpha = s.watermark_opacity.clamp(5.0, 100.0) / 100.0;
    let shadow = (size * 0.06).max(1.0);
    draw_text(img, font, &text, x + shadow, y_top + shadow, size, [0, 0, 0], alpha * 0.55);
    draw_text(img, font, &text, x, y_top, size, s.watermark_color, alpha);
}

/// Rasterizes a single line of text onto an image with alpha blending.
pub fn draw_text(img: &mut RgbaImage, font: &ab_glyph::FontRef<'static>, text: &str, x: f32, y_top: f32, size: f32, color: [u8; 3], alpha: f32) {
    let em = font.units_per_em().unwrap_or(2048.0);
    let px = size * (font.ascent_unscaled() - font.descent_unscaled()) / em;
    let scaled = font.as_scaled(PxScale::from(px));
    let baseline = y_top + scaled.ascent();
    let mut caret = x;
    let mut previous = None;
    let (iw, ih) = (img.width() as i32, img.height() as i32);
    for ch in text.chars() {
        let id = font.glyph_id(ch);
        if let Some(prev) = previous {
            caret += scaled.kern(prev, id);
        }
        let glyph = id.with_scale_and_position(PxScale::from(px), ab_glyph::point(caret, baseline));
        if let Some(outlined) = font.outline_glyph(glyph) {
            let bounds = outlined.px_bounds();
            outlined.draw(|gx, gy, coverage| {
                let px_x = bounds.min.x as i32 + gx as i32;
                let px_y = bounds.min.y as i32 + gy as i32;
                if px_x >= 0 && px_y >= 0 && px_x < iw && px_y < ih {
                    let a = (coverage * alpha).clamp(0.0, 1.0);
                    let p = img.get_pixel_mut(px_x as u32, px_y as u32);
                    for k in 0..3 {
                        p[k] = (p[k] as f32 * (1.0 - a) + color[k] as f32 * a).round() as u8;
                    }
                    p[3] = p[3].max((a * 255.0) as u8);
                }
            });
        }
        caret += scaled.h_advance(id);
        previous = Some(id);
    }
}

pub fn photo_output(name: &str, format: PhotoFormat) -> OutFormat {
    match format {
        PhotoFormat::Source => match crate::util::extension(name).as_str() {
            "png" => OutFormat::Png,
            "webp" => OutFormat::Webp,
            _ => OutFormat::Jpg,
        },
        PhotoFormat::Png => OutFormat::Png,
        PhotoFormat::Jpg => OutFormat::Jpg,
        PhotoFormat::Webp => OutFormat::Webp,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn photo_pipeline() {
        let src = DynamicImage::ImageRgba8(RgbaImage::from_pixel(400, 200, image::Rgba([100, 150, 200, 255])));
        let s = PhotoSettings { rotation: 90, crop: Some([0.0, 0.0, 0.5, 1.0]), max_width: 100, watermark: "PDF Studio".into(), grayscale: true, ..Default::default() };
        let out = render_photo(&src, &s, 1.0);
        assert_eq!(out.width(), 100);
        assert_eq!(out.height(), 100);
        let p = out.get_pixel(5, 5);
        assert_eq!(p[0], p[1]);
    }

    #[test]
    fn converts_to_target() {
        let mut img = RgbaImage::new(1200, 900);
        for (x, y, p) in img.enumerate_pixels_mut() {
            *p = image::Rgba([(x % 255) as u8, (y % 255) as u8, ((x * y) % 255) as u8, 255]);
        }
        let mut png = Vec::new();
        DynamicImage::ImageRgba8(img).write_to(&mut Cursor::new(&mut png), image::ImageFormat::Png).unwrap();
        let out = convert(&png, "x.png", &ConvertOptions { format: OutFormat::Jpg, max_side: 0, target_bytes: 60 * 1024, quality: 92 }).unwrap();
        assert!(out.bytes.len() <= 60 * 1024, "{}", out.bytes.len());
        assert!(out.met_target);
    }
}
