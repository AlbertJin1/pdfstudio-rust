//! Standalone PDF compression.
//!
//! Strategy (keeps native text, vectors, links and forms unless raster fallback is explicitly allowed):
//! 1. Lossless pass — compress uncompressed streams, drop unused objects, object streams.
//! 2. Image-object optimizer — every embedded image is decoded, downsampled to the chosen DPI for the size it is
//!    actually drawn at on the page, optionally converted to grayscale and re-encoded (JPEG for photos,
//!    Flate for flat-colour artwork). Identical images are merged.
//! 3. Ghostscript `pdfwrite` (when installed) is tried with the same DPI/quality; the smaller valid result wins.
//! 4. Presets and size targets ("% of original" or "MB") escalate along a quality ladder until the goal is met.
//! 5. Optional raster fallback renders pages to JPEG as a last resort.

use std::collections::HashMap;
use std::path::PathBuf;

use anyhow::{Result, anyhow};
use image::{DynamicImage, GenericImageView};
use lopdf::{Dictionary, Document, Object, ObjectId, Stream};
use pdfium_render::prelude::*;
use sha2::{Digest, Sha256};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Preset {
    Lossless,
    High,
    #[default]
    Balanced,
    Small,
    Smallest,
    Ultra,
}

impl Preset {
    pub const ALL: [Preset; 6] = [Preset::Lossless, Preset::High, Preset::Balanced, Preset::Small, Preset::Smallest, Preset::Ultra];
    pub fn label(self) -> &'static str {
        match self {
            Preset::Lossless => "Lossless only",
            Preset::High => "High quality",
            Preset::Balanced => "Recommended",
            Preset::Small => "Smaller file",
            Preset::Smallest => "Smallest file",
            Preset::Ultra => "Ultra compressed",
        }
    }
    pub fn description(self) -> &'static str {
        match self {
            Preset::Lossless => "Repacks PDF streams and resources without touching image quality. Keeps native text, vectors, links and forms.",
            Preset::High => "Re-encodes images at up to 250 DPI. Visually near-identical; typically 20–50% smaller on image-heavy PDFs.",
            Preset::Balanced => "Images at up to 150 DPI, tightening automatically until the file is about half its size or the quality floor is reached.",
            Preset::Small => "Strong compression: 110 DPI image cap, JPEG re-encoding and duplicate removal. Aims for about 40% of the original.",
            Preset::Smallest => "Very aggressive: 85 DPI images and low JPEG quality. Aims for about 25% of the original.",
            Preset::Ultra => "Maximum shrink: 66 DPI images, escalating to 50 DPI until about 15% of the original. Fine print inside photos may soften.",
        }
    }
    pub fn defaults(self) -> (u32, u8) {
        match self {
            Preset::Lossless => (300, 88),
            Preset::High => (250, 85),
            Preset::Balanced => (150, 70),
            Preset::Small => (110, 55),
            Preset::Smallest => (85, 42),
            Preset::Ultra => (66, 32),
        }
    }
    fn goal(self) -> Option<f64> {
        match self {
            Preset::Lossless => None,
            Preset::High => Some(0.8),
            Preset::Balanced => Some(0.55),
            Preset::Small => Some(0.38),
            Preset::Smallest => Some(0.25),
            Preset::Ultra => Some(0.15),
        }
    }
    fn ladder_start(self) -> usize {
        match self {
            Preset::Lossless | Preset::High => 0,
            Preset::Balanced => 1,
            Preset::Small => 2,
            Preset::Smallest => 3,
            Preset::Ultra => 4,
        }
    }
}

/// Mild-to-strong ladder shared by presets and target-size mode: (dpi, jpeg quality).
const LADDER: [(u32, u8); 7] = [(250, 85), (150, 70), (110, 55), (85, 42), (66, 32), (56, 26), (50, 20)];
/// Raster fallback profiles: (longest side px, jpeg quality).
const RASTER_PROFILES: [(u32, u8); 9] = [(3600, 88), (3200, 83), (2800, 77), (2400, 71), (2000, 65), (1650, 58), (1350, 51), (1050, 44), (800, 36)];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ColorMode {
    #[default]
    Color,
    Grayscale,
    Monochrome,
}

#[derive(Clone, Debug)]
pub enum Target {
    None,
    Percent(f64),
    Bytes(u64),
}

#[derive(Clone, Debug)]
pub struct CompressOptions {
    pub preset: Preset,
    pub target: Target,
    pub dpi: u32,
    pub quality: u8,
    pub color: ColorMode,
    pub preserve_metadata: bool,
    pub keep_annotations: bool,
    pub merge_duplicates: bool,
    pub allow_raster_fallback: bool,
    pub use_ghostscript: bool,
    pub input_password: Option<String>,
    pub output_password: String,
}

impl Default for CompressOptions {
    fn default() -> Self {
        Self {
            preset: Preset::Balanced,
            target: Target::None,
            dpi: 150,
            quality: 70,
            color: ColorMode::Color,
            preserve_metadata: true,
            keep_annotations: true,
            merge_duplicates: true,
            allow_raster_fallback: false,
            use_ghostscript: true,
            input_password: None,
            output_password: String::new(),
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Analysis {
    pub file_size: u64,
    pub pages: usize,
    pub images: usize,
    pub image_bytes: u64,
    pub fonts: usize,
    pub font_bytes: u64,
    pub content_bytes: u64,
    pub other_stream_bytes: u64,
    pub annotations: usize,
    pub links: usize,
    pub form_fields: usize,
    pub attachments: usize,
    pub bookmarks: bool,
    pub signed: bool,
    pub text_chars: usize,
    pub uncompressed_streams: usize,
    pub scan_like: bool,
}

impl Analysis {
    pub fn summary(&self) -> String {
        let mut parts = vec![format!("{} page{}", self.pages, if self.pages == 1 { "" } else { "s" })];
        parts.push(format!("{} image{} ({})", self.images, if self.images == 1 { "" } else { "s" }, crate::util::format_bytes(self.image_bytes)));
        parts.push(format!("{} font{} ({})", self.fonts, if self.fonts == 1 { "" } else { "s" }, crate::util::format_bytes(self.font_bytes)));
        parts.join(" · ")
    }
}

#[derive(Clone, Debug, Default)]
pub struct Integrity {
    pub pages_ok: bool,
    pub text_ratio: f64,
    pub links_before: usize,
    pub links_after: usize,
    pub annotations_before: usize,
    pub annotations_after: usize,
    pub warnings: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct CompressResult {
    pub bytes: Vec<u8>,
    pub original_size: u64,
    pub method: String,
    pub steps: Vec<String>,
    pub integrity: Integrity,
    pub reached_target: bool,
    pub target_bytes: Option<u64>,
    pub unchanged: bool,
}

impl CompressResult {
    pub fn saved_percent(&self) -> f64 {
        if self.original_size == 0 { 0.0 } else { (1.0 - self.bytes.len() as f64 / self.original_size as f64) * 100.0 }
    }
}

pub fn analyze(bytes: &[u8], password: Option<&str>) -> Result<Analysis> {
    let plain = match password {
        Some(p) if !p.is_empty() => super::secure::decrypt_bytes(bytes, p)?,
        _ => bytes.to_vec(),
    };
    let mut analysis = Analysis { file_size: bytes.len() as u64, ..Default::default() };
    if let Ok(doc) = Document::load_mem(&plain) {
        let mut font_files = std::collections::HashSet::new();
        for (_, object) in doc.objects.iter() {
            match object {
                Object::Stream(stream) => {
                    let len = stream.content.len() as u64;
                    let subtype = stream.dict.get(b"Subtype").and_then(|o| o.as_name()).ok();
                    if subtype == Some(b"Image") {
                        analysis.images += 1;
                        analysis.image_bytes += len;
                    } else if stream.dict.has(b"Length1") || stream.dict.has(b"Length2") || subtype == Some(b"Type1C") || subtype == Some(b"CIDFontType0C") || subtype == Some(b"OpenType") {
                        analysis.font_bytes += len;
                    } else {
                        analysis.other_stream_bytes += len;
                    }
                    if !stream.dict.has(b"Filter") && len > 64 {
                        analysis.uncompressed_streams += 1;
                    }
                }
                Object::Dictionary(dict) => {
                    let ty = dict.get(b"Type").and_then(|o| o.as_name()).ok();
                    if ty == Some(b"Font") {
                        analysis.fonts += 1;
                    }
                    if ty == Some(b"FontDescriptor") {
                        for key in [b"FontFile".as_slice(), b"FontFile2", b"FontFile3"] {
                            if let Ok(Object::Reference(id)) = dict.get(key) {
                                font_files.insert(*id);
                            }
                        }
                    }
                    if dict.get(b"FT").and_then(|o| o.as_name()).ok() == Some(b"Sig") {
                        analysis.signed = true;
                    }
                    if ty == Some(b"Filespec") {
                        analysis.attachments += 1;
                    }
                }
                _ => {}
            }
        }
        analysis.font_bytes = analysis.font_bytes.max(font_files.iter().filter_map(|id| doc.get_object(*id).ok()).filter_map(|o| o.as_stream().ok()).map(|s| s.content.len() as u64).sum());
        if let Ok(catalog) = doc.catalog() {
            analysis.bookmarks = catalog.has(b"Outlines");
            if let Ok(acro) = catalog.get(b"AcroForm").and_then(|o| doc.dereference(o).map(|(_, o)| o.clone())) {
                if let Ok(fields) = acro.as_dict().and_then(|d| d.get(b"Fields")).and_then(|f| doc.dereference(f).map(|(_, o)| o.clone())) {
                    analysis.form_fields = fields.as_array().map(|a| a.len()).unwrap_or(0);
                }
            }
        }
    }
    if let Ok(pdf) = crate::engine::load(&plain, None) {
        analysis.pages = pdf.pages().len() as usize;
        let mut image_area_pages = 0;
        for page in pdf.pages().iter() {
            analysis.annotations += page.annotations().len();
            analysis.links += page.links().len();
            if let Ok(text) = page.text() {
                analysis.text_chars += text.chars().len() as usize;
            }
            let page_area = (page.width().value * page.height().value).max(1.0);
            let covered: f32 = page
                .objects()
                .iter()
                .filter(|o| o.object_type() == PdfPageObjectType::Image)
                .filter_map(|o| o.bounds().ok())
                .map(|q| {
                    let r = q.to_rect();
                    (r.width().value * r.height().value).abs()
                })
                .sum();
            if covered / page_area > 0.8 {
                image_area_pages += 1;
            }
        }
        analysis.scan_like = analysis.pages > 0 && image_area_pages * 2 >= analysis.pages && analysis.text_chars < analysis.pages * 40;
    }
    analysis.content_bytes = analysis.other_stream_bytes;
    Ok(analysis)
}

pub fn ghostscript_path() -> Option<PathBuf> {
    let mut extra = Vec::new();
    for root in ["C:\\Program Files\\gs", "C:\\Program Files (x86)\\gs"] {
        if let Ok(entries) = std::fs::read_dir(root) {
            let mut versions: Vec<PathBuf> = entries.flatten().map(|e| e.path().join("bin")).collect();
            versions.sort();
            versions.reverse();
            extra.extend(versions);
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            extra.push(dir.join("ghostscript").join("bin"));
        }
    }
    extra.push(crate::paths::data_dir().join("ghostscript").join("bin"));
    crate::util::find_program(&["gswin64c.exe", "gswin32c.exe", "gs.exe", "gs"], &extra)
}

pub fn compress(bytes: &[u8], options: &CompressOptions, mut progress: impl FnMut(&str)) -> Result<CompressResult> {
    let original_size = bytes.len() as u64;
    progress("Reading PDF");
    let plain = match options.input_password.as_deref() {
        Some(p) if !p.is_empty() => super::secure::decrypt_bytes(bytes, p)?,
        _ => {
            let probe = Document::load_mem(bytes).map_err(|e| anyhow!("This PDF could not be read: {e}"))?;
            if probe.is_encrypted() {
                // Owner-password-only PDFs open without a password; decrypt them with the empty user password.
                super::secure::decrypt_bytes(bytes, "").map_err(|_| anyhow!("This PDF is password protected. Enter its password to compress it."))?
            } else {
                bytes.to_vec()
            }
        }
    };
    let target_bytes = match options.target {
        Target::None => None,
        Target::Percent(p) => Some(((original_size as f64) * (p.clamp(1.0, 99.0) / 100.0)) as u64),
        Target::Bytes(b) => Some(b.max(1024)),
    };
    let goal_bytes = target_bytes.or_else(|| options.preset.goal().map(|g| (original_size as f64 * g) as u64));
    let mut steps = Vec::new();

    // Base document: annotations / metadata policy applied first.
    let mut base = Document::load_mem(&plain).map_err(|e| anyhow!("This PDF could not be parsed: {e}"))?;
    if !options.keep_annotations {
        remove_annotations(&mut base);
        steps.push("Removed annotations and comments".into());
    }
    if !options.preserve_metadata {
        super::secure::strip_metadata(&mut base);
        steps.push("Removed document metadata".into());
    }
    super::secure::optimize(&mut base);
    let lossless = save_best(&mut base)?;
    steps.push(format!("Lossless repack: {}", crate::util::format_bytes(lossless.len() as u64)));
    let mut best = (lossless.clone(), "Lossless optimization".to_string());

    let lossless_only = options.preset == Preset::Lossless && target_bytes.is_none() && options.color == ColorMode::Color;
    let placements = image_placements(&plain);
    let gs = if options.use_ghostscript { ghostscript_path() } else { None };

    if !lossless_only && options.color != ColorMode::Monochrome {
        // First rung uses the user's DPI/quality; later rungs follow the ladder.
        let mut rungs: Vec<(u32, u8)> = vec![(options.dpi, options.quality)];
        let start = if target_bytes.is_some() { 0 } else { options.preset.ladder_start() };
        let max_extra = if target_bytes.is_some() { LADDER.len() } else { 2 };
        for (i, rung) in LADDER.iter().enumerate().skip(start).take(max_extra + 1) {
            let _ = i;
            if rung.0 < options.dpi || rung.1 < options.quality {
                if !rungs.contains(rung) {
                    rungs.push(*rung);
                }
            }
        }
        for (n, (dpi, quality)) in rungs.iter().enumerate() {
            progress(&format!("Optimizing images at {dpi} DPI · quality {quality}"));
            let mut doc = base.clone();
            let stats = recompress_images(&mut doc, &placements, *dpi, *quality, options.color == ColorMode::Grayscale, options.merge_duplicates);
            super::secure::optimize(&mut doc);
            let candidate = save_best(&mut doc)?;
            steps.push(format!(
                "Image optimizer {dpi} DPI / q{quality}: {} ({} of {} images re-encoded{})",
                crate::util::format_bytes(candidate.len() as u64),
                stats.reencoded,
                stats.total,
                if stats.merged > 0 { format!(", {} duplicates merged", stats.merged) } else { String::new() }
            ));
            if candidate.len() < best.0.len() {
                best = (candidate, format!("Image optimizer ({dpi} DPI, quality {quality})"));
            }
            if let Some(gs) = &gs {
                progress(&format!("Ghostscript pass at {dpi} DPI"));
                match ghostscript(gs, &lossless, *dpi, *quality, options.color == ColorMode::Grayscale) {
                    Ok(candidate) if valid_pdf(&candidate) => {
                        steps.push(format!("Ghostscript {dpi} DPI / q{quality}: {}", crate::util::format_bytes(candidate.len() as u64)));
                        if candidate.len() < best.0.len() {
                            best = (candidate, format!("Ghostscript pdfwrite ({dpi} DPI, quality {quality})"));
                        }
                    }
                    Ok(_) => steps.push("Ghostscript produced an unreadable file; ignored".into()),
                    Err(error) => steps.push(format!("Ghostscript unavailable for this file: {error}")),
                }
            }
            let reached = goal_bytes.map(|g| best.0.len() as u64 <= g).unwrap_or(true);
            if reached || (target_bytes.is_none() && n >= 2) {
                break;
            }
        }
    }

    let mut used_raster = false;
    let over_target = target_bytes.map(|t| best.0.len() as u64 > t).unwrap_or(false);
    if options.color == ColorMode::Monochrome || (options.allow_raster_fallback && over_target) {
        for (side, quality) in RASTER_PROFILES {
            let longest = side.min((options.dpi as f32 * 14.0) as u32).max(800);
            progress(&format!("Rasterizing pages at {longest}px"));
            let candidate = rasterize(&plain, longest, quality, options.color)?;
            steps.push(format!("Raster {longest}px / q{quality}: {}", crate::util::format_bytes(candidate.len() as u64)));
            if candidate.len() < best.0.len() || options.color == ColorMode::Monochrome && !used_raster {
                best = (candidate, format!("Page raster ({longest}px, quality {quality})"));
                used_raster = true;
            }
            if target_bytes.map(|t| best.0.len() as u64 <= t).unwrap_or(true) {
                break;
            }
        }
    }

    let mut unchanged = false;
    if best.0.len() as u64 >= original_size && options.output_password.is_empty() && options.preserve_metadata && options.keep_annotations && options.color == ColorMode::Color {
        best = (bytes.to_vec(), "Original kept (already optimized)".into());
        unchanged = true;
        steps.push("No method produced a smaller file; the original is kept".into());
    }

    progress("Verifying the result");
    let integrity = if unchanged { Integrity { pages_ok: true, text_ratio: 1.0, ..Default::default() } } else { verify(&plain, &best.0, used_raster) };

    let mut output = best.0;
    if !options.output_password.is_empty() {
        progress("Encrypting with AES-256");
        let plain_out = if unchanged { plain.clone() } else { output };
        output = super::secure::finalize(&plain_out, &super::secure::FinalizeOptions { password: options.output_password.clone(), ..Default::default() })?;
        steps.push("Protected with an AES-256 open password".into());
    }
    let reached_target = target_bytes.map(|t| output.len() as u64 <= t).unwrap_or(true);
    Ok(CompressResult { bytes: output, original_size, method: best.1, steps, integrity, reached_target, target_bytes, unchanged })
}

fn save_best(doc: &mut Document) -> Result<Vec<u8>> {
    let mut modern = Vec::new();
    let modern_ok = doc.save_modern(&mut modern).is_ok();
    let mut classic = Vec::new();
    doc.save_to(&mut classic).map_err(|e| anyhow!("Saving failed: {e}"))?;
    Ok(if modern_ok && modern.len() < classic.len() && valid_pdf(&modern) { modern } else { classic })
}

fn valid_pdf(bytes: &[u8]) -> bool {
    bytes.starts_with(b"%PDF") && crate::engine::load(bytes, None).map(|d| d.pages().len() > 0).unwrap_or(false)
}

fn remove_annotations(doc: &mut Document) {
    let pages: Vec<ObjectId> = doc.get_pages().values().copied().collect();
    for id in pages {
        if let Ok(Object::Dictionary(dict)) = doc.get_object_mut(id) {
            dict.remove(b"Annots");
        }
    }
    if let Ok(catalog) = doc.catalog_mut() {
        catalog.remove(b"AcroForm");
    }
    doc.prune_objects();
}

/// Largest displayed size (in inches) of image objects keyed by their pixel dimensions.
fn image_placements(bytes: &[u8]) -> HashMap<(u32, u32), f32> {
    let mut map: HashMap<(u32, u32), f32> = HashMap::new();
    let mut page_max: f32 = 11.0;
    if let Ok(doc) = crate::engine::load(bytes, None) {
        for page in doc.pages().iter() {
            page_max = page_max.max(page.width().value.max(page.height().value) / 72.0);
            for object in page.objects().iter() {
                collect_image_sizes(&object, &mut map);
            }
        }
    }
    map.insert((0, 0), page_max);
    map
}

fn collect_image_sizes(object: &PdfPageObject, map: &mut HashMap<(u32, u32), f32>) {
    if let Some(image) = object.as_image_object() {
        if let (Ok(w), Ok(h), Ok(bounds)) = (image.width(), image.height(), object.bounds()) {
            let r = bounds.to_rect();
            let inches = (r.width().value.abs().max(r.height().value.abs())) / 72.0;
            let entry = map.entry((w as u32, h as u32)).or_insert(0.0);
            *entry = entry.max(inches);
        }
    } else if let Some(form) = object.as_x_object_form_object() {
        for child in form.iter() {
            collect_image_sizes(&child, map);
        }
    }
}

#[derive(Default)]
struct ImageStats {
    total: usize,
    reencoded: usize,
    merged: usize,
}

struct Candidate {
    id: ObjectId,
    stream: Stream,
    components: Option<u8>,
}

/// Resolves the colour component count, following ICCBased streams for their /N.
fn resolve_components(doc: &Document, dict: &Dictionary) -> Option<u8> {
    if let Ok(Object::Array(items)) = dict.get(b"ColorSpace").and_then(|o| doc.dereference(o).map(|(_, o)| o.clone())) {
        if items.first().and_then(|o| o.as_name().ok()) == Some(b"ICCBased") {
            let n = items.get(1).and_then(|o| doc.dereference(o).ok()).and_then(|(_, o)| o.as_stream().ok()).and_then(|s| s.dict.get(b"N").and_then(|n| n.as_i64()).ok());
            return n.map(|n| n as u8).filter(|n| *n == 1 || *n == 3 || *n == 4);
        }
    }
    color_components(dict)
}

fn recompress_images(doc: &mut Document, placements: &HashMap<(u32, u32), f32>, dpi: u32, quality: u8, grayscale: bool, merge: bool) -> ImageStats {
    let mut stats = ImageStats::default();
    // Image streams that are used as soft masks stay untouched.
    let mut masks = std::collections::HashSet::new();
    for object in doc.objects.values() {
        if let Ok(stream) = object.as_stream() {
            if let Ok(Object::Reference(id)) = stream.dict.get(b"SMask") {
                masks.insert(*id);
            }
            if let Ok(Object::Reference(id)) = stream.dict.get(b"Mask") {
                masks.insert(*id);
            }
        }
    }
    let candidates: Vec<Candidate> = doc
        .objects
        .iter()
        .filter_map(|(id, object)| {
            let stream = object.as_stream().ok()?;
            if stream.dict.get(b"Subtype").and_then(|o| o.as_name()).ok() != Some(b"Image") || masks.contains(id) {
                return None;
            }
            Some(Candidate { id: *id, stream: stream.clone(), components: resolve_components(doc, &stream.dict) })
        })
        .collect();
    stats.total = candidates.len();
    let fallback_inches = placements.get(&(0, 0)).copied().unwrap_or(11.0);

    let workers = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).min(8);
    let chunk = candidates.len().div_ceil(workers.max(1)).max(1);
    let results: Vec<(ObjectId, Option<Stream>)> = std::thread::scope(|scope| {
        let handles: Vec<_> = candidates
            .chunks(chunk)
            .map(|part| {
                scope.spawn(move || {
                    part.iter()
                        .map(|c| {
                            let w = c.stream.dict.get(b"Width").and_then(|o| o.as_i64()).unwrap_or(0) as u32;
                            let h = c.stream.dict.get(b"Height").and_then(|o| o.as_i64()).unwrap_or(0) as u32;
                            let inches = placements.get(&(w, h)).copied().unwrap_or(fallback_inches).max(0.5);
                            (c.id, c.components.and_then(|n| reencode_image(&c.stream, n, inches, dpi, quality, grayscale)))
                        })
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        handles.into_iter().flat_map(|h| h.join().unwrap_or_default()).collect()
    });
    for (id, replacement) in results {
        if let Some(stream) = replacement {
            stats.reencoded += 1;
            doc.objects.insert(id, Object::Stream(stream));
        }
    }

    if merge {
        let mut seen: HashMap<Vec<u8>, ObjectId> = HashMap::new();
        let mut remap: HashMap<ObjectId, ObjectId> = HashMap::new();
        for (id, object) in doc.objects.iter() {
            if let Ok(stream) = object.as_stream() {
                if stream.dict.get(b"Subtype").and_then(|o| o.as_name()).ok() != Some(b"Image") {
                    continue;
                }
                let mut hasher = Sha256::new();
                hasher.update(&stream.content);
                for key in [b"Width".as_slice(), b"Height", b"BitsPerComponent", b"Filter", b"ColorSpace", b"SMask", b"Decode", b"DecodeParms", b"ImageMask", b"Mask"] {
                    if let Ok(value) = stream.dict.get(key) {
                        hasher.update(key);
                        hasher.update(format!("{value:?}").as_bytes());
                    }
                }
                let digest = hasher.finalize().to_vec();
                match seen.get(&digest) {
                    Some(first) => {
                        remap.insert(*id, *first);
                    }
                    None => {
                        seen.insert(digest, *id);
                    }
                }
            }
        }
        if !remap.is_empty() {
            stats.merged = remap.len();
            let remap = std::sync::Arc::new(remap);
            let r = remap.clone();
            doc.traverse_objects(move |object| {
                if let Object::Reference(id) = object {
                    if let Some(target) = r.get(id) {
                        *id = *target;
                    }
                }
            });
            for id in remap.keys() {
                doc.objects.remove(id);
            }
        }
    }
    stats
}

/// Decodes and re-encodes one image stream. Returns `None` when the image should be left as it is.
fn reencode_image(stream: &Stream, components: u8, display_inches: f32, dpi: u32, quality: u8, grayscale: bool) -> Option<Stream> {
    let dict = &stream.dict;
    if dict.get(b"ImageMask").and_then(|o| o.as_bool()).unwrap_or(false) || dict.has(b"Decode") {
        return None;
    }
    let filters = filter_names(dict);
    let width = dict.get(b"Width").and_then(|o| o.as_i64()).ok()? as u32;
    let height = dict.get(b"Height").and_then(|o| o.as_i64()).ok()? as u32;
    if width < 48 || height < 48 || stream.content.len() < 6 * 1024 {
        return None;
    }
    // Undo any transport encodings (ASCII85/ASCIIHex/LZW/Flate) in front of the image codec.
    let last = filters.last().map(|f| f.as_slice());
    let decoded: DynamicImage = if last == Some(b"DCTDecode".as_slice()) {
        if components == 4 {
            return None; // CMYK JPEGs keep their colour fidelity.
        }
        let jpeg = if filters.len() == 1 {
            stream.content.clone()
        } else {
            let mut pre = stream.clone();
            let chain: Vec<Object> = filters[..filters.len() - 1].iter().map(|f| Object::Name(f.clone())).collect();
            pre.dict.set("Filter", Object::Array(chain));
            pre.dict.remove(b"DecodeParms");
            pre.decompressed_content().ok()?
        };
        image::load_from_memory_with_format(&jpeg, image::ImageFormat::Jpeg).ok()?
    } else {
        if filters.iter().any(|f| matches!(f.as_slice(), b"JPXDecode" | b"JBIG2Decode" | b"CCITTFaxDecode" | b"RunLengthDecode")) {
            return None;
        }
        if dict.get(b"BitsPerComponent").and_then(|o| o.as_i64()).unwrap_or(8) != 8 {
            return None;
        }
        let raw = if filters.is_empty() { stream.content.clone() } else { stream.decompressed_content().ok()? };
        match components {
            3 if raw.len() >= (width * height * 3) as usize => DynamicImage::ImageRgb8(image::RgbImage::from_raw(width, height, raw[..(width * height * 3) as usize].to_vec())?),
            1 if raw.len() >= (width * height) as usize => DynamicImage::ImageLuma8(image::GrayImage::from_raw(width, height, raw[..(width * height) as usize].to_vec())?),
            _ => return None,
        }
    };

    let target_long = ((display_inches * dpi as f32).round() as u32).max(64);
    let (w, h) = decoded.dimensions();
    let long = w.max(h);
    let mut img = if long as f32 > target_long as f32 * 1.08 {
        let k = target_long as f32 / long as f32;
        decoded.resize_exact(((w as f32 * k).round() as u32).max(1), ((h as f32 * k).round() as u32).max(1), image::imageops::FilterType::CatmullRom)
    } else {
        decoded
    };
    let to_gray = grayscale || components == 1;
    if to_gray {
        img = DynamicImage::ImageLuma8(img.to_luma8());
    }
    let resized = img.dimensions() != (w, h);

    // Flat-colour artwork (logos, charts, screenshots) is kept lossless; photos become JPEG.
    let flat = is_flat_artwork(&img);
    let (content, filter) = if flat && last != Some(b"DCTDecode".as_slice()) {
        if !resized && !grayscale {
            return None;
        }
        let raw = if to_gray { img.to_luma8().into_raw() } else { img.to_rgb8().into_raw() };
        let mut encoder = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::best());
        std::io::Write::write_all(&mut encoder, &raw).ok()?;
        (encoder.finish().ok()?, "FlateDecode")
    } else {
        let mut out = Vec::new();
        let mut encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, quality.clamp(15, 95));
        if to_gray {
            encoder.encode_image(&img.to_luma8()).ok()?;
        } else {
            encoder.encode_image(&img.to_rgb8()).ok()?;
        }
        (out, "DCTDecode")
    };
    if content.len() as f64 > stream.content.len() as f64 * 0.95 {
        return None;
    }
    let (nw, nh) = img.dimensions();
    let mut new_dict = Dictionary::new();
    for (key, value) in dict.iter() {
        if matches!(key.as_slice(), b"Filter" | b"DecodeParms" | b"Length" | b"Width" | b"Height" | b"ColorSpace" | b"BitsPerComponent" | b"Intent") {
            continue;
        }
        new_dict.set(key.clone(), value.clone());
    }
    new_dict.set("Type", Object::Name(b"XObject".to_vec()));
    new_dict.set("Subtype", Object::Name(b"Image".to_vec()));
    new_dict.set("Width", Object::Integer(nw as i64));
    new_dict.set("Height", Object::Integer(nh as i64));
    new_dict.set("BitsPerComponent", Object::Integer(8));
    new_dict.set("ColorSpace", Object::Name(if to_gray { b"DeviceGray".to_vec() } else { b"DeviceRGB".to_vec() }));
    new_dict.set("Filter", Object::Name(filter.as_bytes().to_vec()));
    let mut new_stream = Stream::new(new_dict, content);
    new_stream.allows_compression = false;
    Some(new_stream)
}

fn filter_names(dict: &Dictionary) -> Vec<Vec<u8>> {
    match dict.get(b"Filter") {
        Ok(Object::Name(name)) => vec![name.clone()],
        Ok(Object::Array(items)) => items.iter().filter_map(|o| o.as_name().ok().map(|n| n.to_vec())).collect(),
        _ => Vec::new(),
    }
}

/// Number of colour components for DeviceGray/RGB/CMYK and ICCBased spaces; `None` for anything else.
fn color_components(dict: &Dictionary) -> Option<u8> {
    match dict.get(b"ColorSpace").ok()? {
        Object::Name(name) => match name.as_slice() {
            b"DeviceGray" | b"CalGray" | b"G" => Some(1),
            b"DeviceRGB" | b"CalRGB" | b"RGB" => Some(3),
            b"DeviceCMYK" | b"CMYK" => Some(4),
            _ => None,
        },
        Object::Array(items) => {
            let kind = items.first()?.as_name().ok()?;
            if kind == b"CalRGB" {
                return Some(3);
            }
            if kind == b"CalGray" {
                return Some(1);
            }
            None
        }
        _ => None,
    }
}

/// Few distinct colours → line art / UI screenshot.
fn is_flat_artwork(img: &DynamicImage) -> bool {
    let small = img.thumbnail(96, 96).to_rgb8();
    let mut colors = std::collections::HashSet::new();
    for p in small.pixels() {
        colors.insert([p[0] >> 3, p[1] >> 3, p[2] >> 3]);
        if colors.len() > 180 {
            return false;
        }
    }
    true
}

fn ghostscript(gs: &PathBuf, input: &[u8], dpi: u32, quality: u8, grayscale: bool) -> Result<Vec<u8>> {
    let dir = std::env::temp_dir().join(format!("pdfstudio-gs-{}-{}", std::process::id(), rand::random::<u32>()));
    std::fs::create_dir_all(&dir)?;
    let in_path = dir.join("in.pdf");
    let out_path = dir.join("out.pdf");
    std::fs::write(&in_path, input)?;
    let q = (0.15 + (90.0 - quality as f32) * 0.028).clamp(0.15, 2.5);
    let dict = format!("<< /QFactor {q:.2} /Blend 1 /HSamples [2 1 1 2] /VSamples [2 1 1 2] >>");
    let params = format!("<< /ColorImageDict {dict} /GrayImageDict {dict} /ColorACSImageDict {dict} /GrayACSImageDict {dict} >> setdistillerparams");
    let mut cmd = crate::util::command(gs);
    cmd.args([
        "-sDEVICE=pdfwrite",
        "-dCompatibilityLevel=1.6",
        "-dNOPAUSE",
        "-dBATCH",
        "-dQUIET",
        "-dSAFER",
        "-dDetectDuplicateImages=true",
        "-dCompressFonts=true",
        "-dSubsetFonts=true",
        "-dPreserveAnnots=true",
        "-dAutoRotatePages=/None",
        "-dDownsampleColorImages=true",
        "-dDownsampleGrayImages=true",
        "-dDownsampleMonoImages=true",
        "-dColorImageDownsampleType=/Bicubic",
        "-dGrayImageDownsampleType=/Bicubic",
        "-dColorImageDownsampleThreshold=1.1",
        "-dGrayImageDownsampleThreshold=1.1",
        "-dAutoFilterColorImages=false",
        "-dAutoFilterGrayImages=false",
        "-dColorImageFilter=/DCTEncode",
        "-dGrayImageFilter=/DCTEncode",
    ]);
    cmd.arg(format!("-dColorImageResolution={dpi}"));
    cmd.arg(format!("-dGrayImageResolution={dpi}"));
    cmd.arg(format!("-dMonoImageResolution={}", (dpi * 2).max(300)));
    if grayscale {
        cmd.args(["-sColorConversionStrategy=Gray", "-dProcessColorModel=/DeviceGray"]);
    }
    cmd.arg(format!("-sOutputFile={}", out_path.display()));
    cmd.args(["-c", &params, "-f"]);
    cmd.arg(&in_path);
    let output = cmd.output().map_err(|e| anyhow!("could not start Ghostscript: {e}"))?;
    let result = if output.status.success() {
        std::fs::read(&out_path).map_err(|e| anyhow!("{e}"))
    } else {
        Err(anyhow!("{}", String::from_utf8_lossy(&output.stderr).lines().last().unwrap_or("Ghostscript failed")))
    };
    let _ = std::fs::remove_dir_all(&dir);
    result
}

/// Renders every page to JPEG (or 1-bit-like grayscale for monochrome) and rebuilds the PDF from the images.
pub fn rasterize(bytes: &[u8], longest: u32, quality: u8, color: ColorMode) -> Result<Vec<u8>> {
    let pdfium = crate::engine::pdfium()?;
    let src = crate::engine::load(bytes, None)?;
    let mut out = pdfium.create_new_pdf().map_err(|e| anyhow!("{e:?}"))?;
    for (i, page) in src.pages().iter().enumerate() {
        let (pw, ph) = (page.width().value, page.height().value);
        let rendered = super::render::render_page_fit(&page, longest, 0)?;
        let mut new_page = out.pages_mut().create_page_at_end(PdfPagePaperSize::from_points(PdfPoints::new(pw), PdfPoints::new(ph))).map_err(|e| anyhow!("{e:?}"))?;
        let mut object = match color {
            ColorMode::Monochrome => {
                let mut gray = DynamicImage::ImageRgba8(rendered).to_luma8();
                for p in gray.pixels_mut() {
                    p[0] = if p[0] > 160 { 255 } else { 0 };
                }
                PdfPageImageObject::new(&out, &DynamicImage::ImageLuma8(gray)).map_err(|e| anyhow!("{e:?}"))?
            }
            _ => {
                let img = DynamicImage::ImageRgba8(rendered);
                let mut jpeg = Vec::new();
                let mut encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, quality);
                if color == ColorMode::Grayscale {
                    encoder.encode_image(&img.to_luma8())?;
                } else {
                    encoder.encode_image(&img.to_rgb8())?;
                }
                PdfPageImageObject::new_from_jpeg_reader(&out, std::io::Cursor::new(jpeg)).map_err(|e| anyhow!("page {}: {e:?}", i + 1))?
            }
        };
        object.scale(pw, ph).map_err(|e| anyhow!("{e:?}"))?;
        new_page.objects_mut().add_image_object(object).map_err(|e| anyhow!("{e:?}"))?;
    }
    let raw = out.save_to_bytes().map_err(|e| anyhow!("{e:?}"))?;
    let mut doc = Document::load_mem(&raw).map_err(|e| anyhow!("{e}"))?;
    super::secure::optimize(&mut doc);
    save_best(&mut doc)
}

/// Compares the compressed file with the source.
pub fn verify(before: &[u8], after: &[u8], rasterized: bool) -> Integrity {
    let mut integrity = Integrity { text_ratio: 1.0, ..Default::default() };
    let (Ok(a), Ok(b)) = (crate::engine::load(before, None), crate::engine::load(after, None)) else {
        integrity.warnings.push("The compressed file could not be re-opened for verification.".into());
        return integrity;
    };
    let pa = a.pages().len();
    let pb = b.pages().len();
    integrity.pages_ok = pa == pb;
    if pa != pb {
        integrity.warnings.push(format!("Page count changed from {pa} to {pb}."));
        return integrity;
    }
    let mut chars_a = 0usize;
    let mut chars_b = 0usize;
    for i in 0..pa {
        let (Ok(x), Ok(y)) = (a.pages().get(i), b.pages().get(i)) else { continue };
        if (x.width().value - y.width().value).abs() > 1.0 || (x.height().value - y.height().value).abs() > 1.0 {
            integrity.warnings.push(format!("Page {} changed size.", i + 1));
        }
        chars_a += x.text().map(|t| t.chars().len() as usize).unwrap_or(0);
        chars_b += y.text().map(|t| t.chars().len() as usize).unwrap_or(0);
        integrity.links_before += x.links().len();
        integrity.links_after += y.links().len();
        integrity.annotations_before += x.annotations().len();
        integrity.annotations_after += y.annotations().len();
    }
    integrity.text_ratio = if chars_a == 0 { 1.0 } else { chars_b as f64 / chars_a as f64 };
    if rasterized && chars_a > 0 {
        integrity.warnings.push("Pages were rasterized: text is no longer selectable or searchable.".into());
    } else if integrity.text_ratio < 0.98 {
        integrity.warnings.push(format!("Only {:.0}% of the selectable text was preserved.", integrity.text_ratio * 100.0));
    }
    if integrity.links_after < integrity.links_before && !rasterized {
        integrity.warnings.push(format!("{} link(s) were not preserved.", integrity.links_before - integrity.links_after));
    }
    integrity
}
