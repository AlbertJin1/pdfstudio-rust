//! The document's own fonts: which characters they can still write, how wide those are, and what they look like.
//!
//! Most PDFs embed only the characters they use, under private codes. Whether a character can be written is
//! therefore found out by writing it and reading it back. The outlines are turned into a small font file, so
//! that the editor shows text in exactly the letters of the document while it is being changed.

use std::collections::{BTreeSet, HashMap};

use anyhow::{Result, anyhow};
use pdfium_render::prelude::*;

use super::blocks::PageObjects;

/// Characters worth trying even when the page does not use them.
const COMMON: &str = "–—‘’“”„•…€₱©®™°±×÷·£¥§¿¡«»ÀÁÂÃÄÅÆÇÈÉÊËÌÍÎÏÑÒÓÔÕÖØÙÚÛÜÝßàáâãäåæçèéêëìíîïñòóôõöøùúûüýÿ−≤≥≠√∞";
const MAX_FONTS: usize = 40;

/// For each font of the page: the fonts inside the document that go by its name (large character sets are
/// often split over several).
pub type Tokens = Vec<Vec<PdfFontToken>>;

pub fn tokens(page: &PdfPage, content: &PageObjects) -> Tokens {
    let mut out: Tokens = vec![Vec::new(); content.fonts.len()];
    for object in page.objects().iter() {
        if let Some(text) = object.as_text_object() {
            let font = text.font();
            let token = font.token();
            if out.iter().any(|t| t.contains(&token)) {
                continue;
            }
            let id = font.name();
            if let Some(i) = content.fonts.iter().position(|f| f.id == id) {
                out[i].push(token);
            }
        }
    }
    out
}

/// Finds out what every font of the page can write. Leaves the page as it was.
pub fn learn(doc: &PdfDocument<'static>, page: &mut PdfPage<'static>, content: &mut PageObjects, outlines: bool) -> Result<Tokens> {
    let tokens = tokens(page, content);
    page.set_content_regeneration_strategy(PdfPageContentRegenerationStrategy::Manual);
    struct Trial {
        font: usize,
        variant: u8,
        ch: char,
    }
    // Every trial has its own place, which tells them apart when they are read back.
    const STEP: f32 = 40.0;
    const COLUMNS: usize = 64;
    let place = |n: usize| ((n % COLUMNS) as f32 * STEP + 20.0, -200.0 - (n / COLUMNS) as f32 * STEP);
    let first = page.objects().len();
    let mut trials: Vec<Trial> = Vec::new();
    for (font, variants) in tokens.iter().enumerate().take(MAX_FONTS) {
        let mut chars: BTreeSet<char> = (' '..='~').chain(COMMON.chars()).collect();
        chars.extend(content.fonts[font].widths.keys().filter(|c| !c.is_control()));
        // A space only shows between two letters.
        let spaced = format!("{0} {0}", anchor(content, font));
        for (variant, token) in variants.iter().enumerate().take(4) {
            for ch in &chars {
                let Ok(mut object) = PdfPageTextObject::new(doc, if *ch == ' ' { spaced.clone() } else { ch.to_string() }, *token, PdfPoints::new(8.0)) else { continue };
                let (x, y) = place(trials.len());
                object.apply_matrix(PdfMatrix::new(1.0, 0.0, 0.0, 1.0, x, y)).map_err(|e| anyhow!("{e:?}"))?;
                page.objects_mut().add_text_object(object).map_err(|e| anyhow!("{e:?}"))?;
                trials.push(Trial { font, variant: variant as u8, ch: *ch });
            }
        }
    }
    let mut read: HashMap<usize, String> = HashMap::new();
    if let Ok(text) = page.text() {
        for ch in text.chars().iter() {
            let (Some(c), Ok((x, y))) = (ch.unicode_char(), ch.origin()) else { continue };
            if y.value > -199.0 || ch.is_generated().unwrap_or(false) {
                continue;
            }
            let (column, row) = (((x.value - 19.0) / STEP).floor(), ((-200.0 - y.value) / STEP).round());
            if column >= 0.0 && row >= 0.0 && (column as usize) < COLUMNS {
                read.entry(row as usize * COLUMNS + column as usize).or_default().push(if matches!(c, '\u{2}' | '\u{FFFE}') { '-' } else { c });
            }
        }
    }
    for n in (0..trials.len()).rev() {
        page.objects_mut().remove_object_at_index(first + n).map_err(|e| anyhow!("{e:?}"))?;
    }
    let mut shapes: Vec<Vec<(char, f32, Vec<Contour>)>> = vec![Vec::new(); tokens.len()];
    // One of the document's fonts per token, for measuring.
    let mut holders: HashMap<(usize, u8), usize> = HashMap::new();
    for (index, object) in page.objects().iter().enumerate() {
        if let Some(text) = object.as_text_object() {
            let token = text.font().token();
            for (font, variants) in tokens.iter().enumerate() {
                if let Some(variant) = variants.iter().position(|t| *t == token) {
                    holders.entry((font, variant as u8)).or_insert(index);
                }
            }
        }
    }
    let mut proven: HashMap<(usize, u8), Vec<char>> = HashMap::new();
    for (n, trial) in trials.iter().enumerate() {
        let back = read.get(&n).map(String::as_str).unwrap_or("");
        let same = if trial.ch == ' ' { back == format!("{0} {0}", anchor(content, trial.font)) } else { back.chars().eq([trial.ch]) };
        if same {
            proven.entry((trial.font, trial.variant)).or_default().push(trial.ch);
        }
    }
    for font in 0..tokens.len() {
        for variant in 0..tokens[font].len().min(4) as u8 {
            let (Some(chars), Some(holder)) = (proven.get(&(font, variant)), holders.get(&(font, variant))) else { continue };
            let object = page.objects().get(*holder).map_err(|e| anyhow!("{e:?}"))?;
            let Some(text) = object.as_text_object() else { continue };
            let own = text.font();
            for ch in chars {
                if content.fonts[font].letters.contains_key(ch) || *ch as u32 > 0xfff0 {
                    continue;
                }
                let Ok(glyph) = own.glyphs().get(*ch as u32 as u16) else { continue };
                let mut width = glyph.width_at_font_size(PdfPoints::new(1000.0)).value / 1000.0;
                if width <= 0.0 {
                    match content.fonts[font].widths.get(ch) {
                        Some(seen) => width = *seen,
                        None => continue,
                    }
                }
                let outline = glyph.segments_at_font_size(PdfPoints::new(1000.0)).map(|s| contours(&s)).unwrap_or_default();
                // A character without a shape would be written invisibly.
                if outline.is_empty() && *ch != ' ' {
                    continue;
                }
                content.fonts[font].letters.insert(*ch, (variant, width));
                if outlines {
                    shapes[font].push((*ch, width, outline));
                }
            }
        }
        content.fonts[font].learned = true;
        if outlines && shapes[font].len() > 1 {
            content.fonts[font].face = Some(build(std::mem::take(&mut shapes[font])).into());
        }
    }
    Ok(tokens)
}

/// A letter the font is known to have.
fn anchor(content: &PageObjects, font: usize) -> char {
    content.fonts[font].widths.keys().copied().filter(|c| c.is_ascii_alphanumeric()).min().unwrap_or('a')
}

/// Points of a closed curve in font units (em = 1), each with whether it lies on the curve.
type Contour = Vec<(f32, f32, bool)>;

fn contours(path: &PdfFontGlyphPath) -> Vec<Contour> {
    let mut out: Vec<Contour> = Vec::new();
    let mut control: Vec<(f32, f32)> = Vec::new();
    for i in 0..path.len() {
        let Ok(segment) = path.get(i) else { continue };
        let at = (segment.x().value, segment.y().value);
        match segment.segment_type() {
            PdfPathSegmentType::MoveTo => out.push(vec![(at.0, at.1, true)]),
            PdfPathSegmentType::LineTo => {
                if let Some(contour) = out.last_mut() {
                    contour.push((at.0, at.1, true));
                }
            }
            PdfPathSegmentType::BezierTo => {
                control.push(at);
                if control.len() == 3
                    && let Some(contour) = out.last_mut()
                {
                    let start = contour.last().map(|p| (p.0, p.1)).unwrap_or(control[0]);
                    quadratics(contour, start, control[0], control[1], control[2]);
                    control.clear();
                }
            }
            PdfPathSegmentType::Unknown => {}
        }
    }
    for contour in &mut out {
        while contour.len() > 1 && contour.last().map(|p| (p.0, p.1)) == contour.first().map(|p| (p.0, p.1)) {
            contour.pop();
        }
    }
    out.retain(|c| c.len() > 2);
    out
}

/// TrueType curves have one control point; a cubic curve becomes one or more of them.
fn quadratics(out: &mut Contour, p0: (f32, f32), c1: (f32, f32), c2: (f32, f32), p3: (f32, f32)) {
    let bend = (p3.0 - 3.0 * c2.0 + 3.0 * c1.0 - p0.0).hypot(p3.1 - 3.0 * c2.1 + 3.0 * c1.1 - p0.1);
    let parts = if bend < 0.004 { 1 } else if bend < 0.1 { 2 } else { 4 };
    let point = |t: f32| {
        let u = 1.0 - t;
        let f = |a: f32, b: f32, c: f32, d: f32| u * u * u * a + 3.0 * u * u * t * b + 3.0 * u * t * t * c + t * t * t * d;
        (f(p0.0, c1.0, c2.0, p3.0), f(p0.1, c1.1, c2.1, p3.1))
    };
    let slope = |t: f32| {
        let u = 1.0 - t;
        let f = |a: f32, b: f32, c: f32, d: f32| 3.0 * (u * u * (b - a) + 2.0 * u * t * (c - b) + t * t * (d - c));
        (f(p0.0, c1.0, c2.0, p3.0), f(p0.1, c1.1, c2.1, p3.1))
    };
    let step = 1.0 / parts as f32;
    for i in 0..parts {
        let (t0, t1) = (i as f32 * step, (i + 1) as f32 * step);
        let (a, b, da, db) = (point(t0), if i + 1 == parts { p3 } else { point(t1) }, slope(t0), slope(t1));
        // Middle of the two control points of this stretch of the curve.
        let cx = (a.0 + da.0 * step / 3.0) * 0.75 - a.0 * 0.25 + (b.0 - db.0 * step / 3.0) * 0.75 - b.0 * 0.25;
        let cy = (a.1 + da.1 * step / 3.0) * 0.75 - a.1 * 0.25 + (b.1 - db.1 * step / 3.0) * 0.75 - b.1 * 0.25;
        out.push((cx, cy, false));
        out.push((b.0, b.1, true));
    }
}

fn build(mut glyphs: Vec<(char, f32, Vec<Contour>)>) -> Vec<u8> {
    const EM: f32 = 4000.0;
    glyphs.sort_by_key(|g| g.0);
    glyphs.dedup_by_key(|g| g.0);
    let unit = |v: f32| (v * EM).round().clamp(-32000.0, 32000.0) as i16;
    let be = |v: &[i16]| v.iter().flat_map(|v| v.to_be_bytes()).collect::<Vec<u8>>();
    let (mut glyf, mut loca, mut hmtx) = (Vec::new(), vec![0u32, 0], be(&[(EM * 0.5) as i16, 0]));
    let (mut most_points, mut most_contours) = (0, 0);
    let mut all = [i16::MAX, i16::MAX, i16::MIN, i16::MIN];
    for (_, width, contours) in &glyphs {
        let points: Vec<(i16, i16, bool)> = contours.iter().flatten().map(|p| (unit(p.0), unit(p.1), p.2)).collect();
        if !points.is_empty() {
            let bounds = points.iter().fold([i16::MAX, i16::MAX, i16::MIN, i16::MIN], |b, p| [b[0].min(p.0), b[1].min(p.1), b[2].max(p.0), b[3].max(p.1)]);
            all = [all[0].min(bounds[0]), all[1].min(bounds[1]), all[2].max(bounds[2]), all[3].max(bounds[3])];
            glyf.extend(be(&[contours.len() as i16]));
            glyf.extend(be(&bounds));
            let mut end = 0u16;
            for contour in contours {
                end += contour.len() as u16;
                glyf.extend((end - 1).to_be_bytes());
            }
            glyf.extend([0, 0]);
            glyf.extend(points.iter().map(|p| u8::from(p.2)));
            for axis in 0..2 {
                let mut last = 0i16;
                for p in &points {
                    let v = if axis == 0 { p.0 } else { p.1 };
                    glyf.extend(v.wrapping_sub(last).to_be_bytes());
                    last = v;
                }
            }
            glyf.resize(glyf.len().next_multiple_of(4), 0);
            most_points = most_points.max(points.len());
            most_contours = most_contours.max(contours.len());
            hmtx.extend(be(&[unit(*width), bounds[0]]));
        } else {
            hmtx.extend(be(&[unit(*width), 0]));
        }
        loca.push(glyf.len() as u32);
    }
    if all[0] > all[2] {
        all = [0; 4];
    }
    let count = glyphs.len() as u16 + 1;
    let (up, down) = ((EM * 0.95) as i16, (EM * -0.25) as i16);
    let mut head: Vec<u8> = [0x00010000u32, 0x00010000, 0, 0x5F0F3CF5].iter().flat_map(|v| v.to_be_bytes()).collect();
    head.extend([0u16, EM as u16].iter().flat_map(|v| v.to_be_bytes()));
    head.extend([0u8; 16]);
    head.extend(be(&all));
    head.extend(be(&[0, 6, 2, 1, 0]));
    let mut hhea: Vec<u8> = 0x00010000u32.to_be_bytes().to_vec();
    hhea.extend(be(&[up, down, 0, (EM * 2.0) as i16, 0, 0, all[2], 1, 0, 0, 0, 0, 0, 0, 0]));
    hhea.extend(count.to_be_bytes());
    let mut maxp: Vec<u8> = 0x00010000u32.to_be_bytes().to_vec();
    maxp.extend([count, most_points as u16, most_contours as u16, 0, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0].iter().flat_map(|v| v.to_be_bytes()));
    let mut post: Vec<u8> = 0x00030000u32.to_be_bytes().to_vec();
    post.extend([0u8; 28]);
    let cmap = crate::fonts::char_table(glyphs.iter().enumerate().map(|(i, g)| (g.0, i as u16 + 1)));
    crate::fonts::font_file(&[
        (b"cmap", cmap),
        (b"glyf", glyf),
        (b"head", head),
        (b"hhea", hhea),
        (b"hmtx", hmtx),
        (b"loca", loca.iter().flat_map(|v| v.to_be_bytes()).collect()),
        (b"maxp", maxp),
        (b"post", post),
    ])
}
