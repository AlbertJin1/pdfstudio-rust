//! Bundled fonts (Liberation, SIL Open Font License — metric-compatible with Arial/Helvetica and Times New Roman).

use std::path::PathBuf;
use std::sync::OnceLock;

use ab_glyph::FontRef;

pub static SANS_REGULAR: &[u8] = include_bytes!("../assets/fonts/LiberationSans-Regular.ttf");
pub static SANS_BOLD: &[u8] = include_bytes!("../assets/fonts/LiberationSans-Bold.ttf");
pub static SANS_ITALIC: &[u8] = include_bytes!("../assets/fonts/LiberationSans-Italic.ttf");
pub static SANS_BOLD_ITALIC: &[u8] = include_bytes!("../assets/fonts/LiberationSans-BoldItalic.ttf");
pub static SERIF_REGULAR: &[u8] = include_bytes!("../assets/fonts/LiberationSerif-Regular.ttf");
pub static SERIF_BOLD: &[u8] = include_bytes!("../assets/fonts/LiberationSerif-Bold.ttf");

pub fn sans_regular() -> &'static FontRef<'static> {
    static F: OnceLock<FontRef<'static>> = OnceLock::new();
    F.get_or_init(|| FontRef::try_from_slice(SANS_REGULAR).expect("bundled font"))
}

pub fn sans_bold() -> &'static FontRef<'static> {
    static F: OnceLock<FontRef<'static>> = OnceLock::new();
    F.get_or_init(|| FontRef::try_from_slice(SANS_BOLD).expect("bundled font"))
}

/// ab_glyph font for measuring text drawn with [`bytes_for`].
pub fn font_ref(serif: bool, bold: bool, italic: bool) -> &'static FontRef<'static> {
    static FONTS: OnceLock<Vec<FontRef<'static>>> = OnceLock::new();
    let fonts = FONTS.get_or_init(|| [SANS_REGULAR, SANS_BOLD, SANS_ITALIC, SANS_BOLD_ITALIC, SERIF_REGULAR, SERIF_BOLD].iter().map(|b| FontRef::try_from_slice(b).expect("bundled font")).collect());
    let index = match (serif, bold, italic) {
        (true, true, _) => 5,
        (true, false, _) => 4,
        (false, true, true) => 3,
        (false, false, true) => 2,
        (false, true, false) => 1,
        (false, false, false) => 0,
    };
    &fonts[index]
}

/// Advance width of `text` in points for a font at `size` points (PDF-style em scaling).
pub fn measure(font: &FontRef<'static>, text: &str, size: f32) -> f32 {
    use ab_glyph::{Font, ScaleFont};
    let em = font.units_per_em().unwrap_or(2048.0);
    let scaled = font.as_scaled(ab_glyph::PxScale::from(size));
    let k = (font.ascent_unscaled() - font.descent_unscaled()) / em;
    let mut width = 0.0;
    let mut previous = None;
    for ch in text.chars() {
        let id = font.glyph_id(ch);
        if let Some(prev) = previous {
            width += scaled.kern(prev, id);
        }
        width += scaled.h_advance(id);
        previous = Some(id);
    }
    width * k
}

/// Font bytes for a family/style request (used when embedding TrueType fonts into PDFs).
pub fn bytes_for(serif: bool, bold: bool, italic: bool) -> &'static [u8] {
    match (serif, bold, italic) {
        (true, true, _) => SERIF_BOLD,
        (true, false, _) => SERIF_REGULAR,
        (false, true, true) => SANS_BOLD_ITALIC,
        (false, true, false) => SANS_BOLD,
        (false, false, true) => SANS_ITALIC,
        (false, false, false) => SANS_REGULAR,
    }
}

// ---------------------------------------------------------------------------------------------------------
// Installed fonts

/// A font family installed on this computer.
pub struct SystemFont {
    pub name: String,
    /// Regular, bold, italic, bold italic: file and position of the face in it (0 unless it is a collection).
    files: [Option<(PathBuf, u32)>; 4],
    /// The name as PDFs spell it: lower case, without spaces and punctuation.
    key: String,
    loaded: [OnceLock<Option<Face>>; 4],
    ready: [OnceLock<Option<PdfFace>>; 4],
}

type Face = (&'static [u8], FontRef<'static>);

/// Not offered as separate fonts: the editor writes these as standard PDF fonts, which every reader has.
const STANDARD: [&str; 3] = ["arial", "timesnewroman", "couriernew"];
const SYMBOLS: [&str; 11] = ["marlett", "webdings", "wingdings", "wingdings2", "wingdings3", "symbol", "segoemdl2assets", "segoefluenticons", "hololensmdl2assets", "segoeuiemoji", "msoutlook"];

fn key_of(name: &str) -> String {
    name.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect()
}

fn be16(b: &[u8], at: usize) -> Option<usize> {
    Some(u16::from_be_bytes([*b.get(at)?, *b.get(at + 1)?]) as usize)
}

fn be32(b: &[u8], at: usize) -> Option<usize> {
    Some(u32::from_be_bytes([*b.get(at)?, *b.get(at + 1)?, *b.get(at + 2)?, *b.get(at + 3)?]) as usize)
}

/// Family name, bold and italic of one face, read without loading the whole file. `None` for faces that cannot
/// be written into a PDF (not TrueType, variable, or not licensed for embedding).
fn describe(file: &mut std::fs::File, at: u32) -> Option<(String, bool, bool)> {
    use std::io::{Read, Seek, SeekFrom};
    let mut read = |at: usize, len: usize| -> Option<Vec<u8>> {
        file.seek(SeekFrom::Start(at as u64)).ok()?;
        let mut out = vec![0; len];
        file.read_exact(&mut out).ok()?;
        Some(out)
    };
    let head = read(at as usize, 12)?;
    let directory = read(at as usize + 12, be16(&head, 4)? * 16)?;
    let table = |tag: &[u8; 4]| directory.chunks(16).find(|r| r[..4] == tag[..]).and_then(|r| Some((be32(r, 8)?, be32(r, 12)?)));
    if table(b"glyf").is_none() || table(b"fvar").is_some() {
        return None;
    }
    let (os2, len) = table(b"OS/2")?;
    let os2 = read(os2, len.min(64))?;
    if be16(&os2, 8)? & 0xf == 2 {
        return None;
    }
    let selection = be16(&os2, 62)?;
    let (name, len) = table(b"name")?;
    let names = read(name, len)?;
    let strings = be16(&names, 4)?;
    let mut family = None;
    for i in 0..be16(&names, 2)? {
        let r = 6 + i * 12;
        if be16(&names, r)? == 3 && be16(&names, r + 6)? == 1 {
            let (len, from) = (be16(&names, r + 8)?, strings + be16(&names, r + 10)?);
            let text: Vec<u16> = names.get(from..from + len)?.chunks_exact(2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect();
            let english = be16(&names, r + 4)? == 0x409;
            if english || family.is_none() {
                family = Some(String::from_utf16_lossy(&text));
            }
        }
    }
    Some((family?, selection & 0x20 != 0, selection & 1 != 0))
}

/// Every usable font family on this computer, by name.
pub fn system_fonts() -> &'static [SystemFont] {
    static FOUND: OnceLock<Vec<SystemFont>> = OnceLock::new();
    FOUND.get_or_init(|| {
        use std::io::Read;
        let windir = std::env::var_os("WINDIR").map(PathBuf::from).unwrap_or_else(|| "C:\\Windows".into());
        let mut folders = vec![windir.join("Fonts")];
        folders.extend(std::env::var_os("LOCALAPPDATA").map(|p| PathBuf::from(p).join("Microsoft\\Windows\\Fonts")));
        let mut out: Vec<SystemFont> = Vec::new();
        for path in folders.iter().filter_map(|f| std::fs::read_dir(f).ok()).flatten().flatten().map(|e| e.path()) {
            let ext = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
            if !matches!(ext.as_str(), "ttf" | "ttc") {
                continue;
            }
            let Ok(mut file) = std::fs::File::open(&path) else { continue };
            let mut faces = vec![0u32];
            let mut head = [0u8; 12];
            if file.read_exact(&mut head).is_ok() && &head[..4] == b"ttcf" {
                let mut offsets = vec![0; be32(&head, 8).unwrap_or(0).min(64) * 4];
                if file.read_exact(&mut offsets).is_ok() {
                    faces = offsets.chunks(4).filter_map(|c| be32(c, 0)).map(|v| v as u32).collect();
                }
            }
            for at in faces {
                let Some((name, bold, italic)) = describe(&mut file, at) else { continue };
                let key = key_of(&name);
                if name.starts_with('@') || STANDARD.contains(&key.as_str()) || SYMBOLS.contains(&key.as_str()) || key.contains("symbol") {
                    continue;
                }
                let style = style_index(bold, italic);
                let slot = match out.iter().position(|f| f.key == key) {
                    Some(i) => i,
                    None => {
                        out.push(SystemFont { name, files: Default::default(), key, loaded: Default::default(), ready: Default::default() });
                        out.len() - 1
                    }
                };
                out[slot].files[style].get_or_insert((path.clone(), at));
            }
        }
        out.sort_by_key(|f| f.name.to_lowercase());
        out
    })
}

fn style_index(bold: bool, italic: bool) -> usize {
    usize::from(bold) + 2 * usize::from(italic)
}

fn system(font: u16, bold: bool, italic: bool) -> Option<&'static Face> {
    let family = system_fonts().get(font as usize)?;
    let style = style_index(bold, italic);
    family.loaded[style]
        .get_or_init(|| {
            // Read once and kept for the life of the process.
            let (path, at) = [style, style & 1, style & 2, 0, 1, 2, 3].iter().find_map(|s| family.files[*s].as_ref())?;
            let bytes = std::fs::read(path).ok()?;
            let bytes = if bytes.starts_with(b"ttcf") { single_face(&bytes, *at as usize)? } else { bytes };
            let bytes: &'static [u8] = bytes.leak();
            FontRef::try_from_slice(bytes).ok().map(|f| (bytes, f))
        })
        .as_ref()
}

/// Size of a font's file, without reading it.
pub fn system_size(font: u16) -> u64 {
    system_fonts().get(font as usize).and_then(|f| f.files.iter().flatten().next()).and_then(|f| std::fs::metadata(&f.0).ok()).map(|m| m.len()).unwrap_or(0)
}

pub fn system_bytes(font: u16, bold: bool, italic: bool) -> Option<&'static [u8]> {
    system(font, bold, italic).map(|(bytes, _)| *bytes)
}

pub fn system_ref(font: u16, bold: bool, italic: bool) -> Option<&'static FontRef<'static>> {
    system(font, bold, italic).map(|(_, font)| font)
}

/// Installed font with this family name.
pub fn system_named(name: &str) -> Option<u16> {
    static BY_NAME: OnceLock<std::collections::HashMap<&'static str, u16>> = OnceLock::new();
    BY_NAME.get_or_init(|| system_fonts().iter().enumerate().map(|(i, f)| (f.name.as_str(), i as u16)).collect()).get(name).copied()
}

/// Whether a family has an italic of its own.
pub fn system_italic(font: u16) -> bool {
    system_fonts().get(font as usize).is_some_and(|f| f.files[2].is_some() || f.files[3].is_some())
}

/// How a word processor lays out a family: ascent and natural line height for size 1, and the font that knows its widths.
#[derive(Clone, Copy)]
pub struct LineMetrics {
    pub ascent: f32,
    pub height: f32,
    pub font: Option<&'static FontRef<'static>>,
}

impl LineMetrics {
    pub fn advance(&self, ch: char) -> Option<f32> {
        use ab_glyph::Font;
        let font = self.font?;
        let id = font.glyph_id(ch);
        (id.0 != 0).then(|| font.h_advance_unscaled(id) / font.units_per_em().unwrap_or(2048.0))
    }
}

pub fn line_metrics(family: &str, bold: bool, italic: bool) -> LineMetrics {
    match family {
        "Arial" => return LineMetrics { ascent: 0.905, height: 1.15, font: Some(font_ref(false, bold, italic)) },
        "Times New Roman" => return LineMetrics { ascent: 0.891, height: 1.15, font: (!italic).then(|| font_ref(true, bold, false)) },
        "Courier New" => return LineMetrics { ascent: 0.833, height: 1.133, font: None },
        _ => {}
    }
    let key = key_of(family);
    let found = system_fonts().iter().position(|f| f.key == key).and_then(|i| system(i as u16, bold, italic));
    let Some((bytes, font)) = found else { return LineMetrics { ascent: 0.9, height: 1.17, font: None } };
    let read = || {
        let table = |tag: &[u8; 4]| (0..be16(bytes, 4)?).map(|i| 12 + i * 16).find(|r| bytes.get(*r..r + 4) == Some(&tag[..])).and_then(|r| be32(bytes, r + 8));
        let (os2, hhea, head) = (table(b"OS/2")?, table(b"hhea")?, table(b"head")?);
        let em = be16(bytes, head + 18)? as f32;
        let signed = |at: usize| be16(bytes, at).map(|v| v as u16 as i16 as f32 / em);
        let (ascent, descent) = (be16(bytes, os2 + 74)? as f32 / em, be16(bytes, os2 + 76)? as f32 / em);
        if be16(bytes, os2 + 62)? & 0x80 != 0 {
            let (a, d, gap) = (signed(os2 + 68)?, -signed(os2 + 70)?, signed(os2 + 72)?);
            return Some((a, a + d + gap.max(0.0)));
        }
        let gap = (signed(hhea + 8)? - (ascent + descent - (signed(hhea + 4)? - signed(hhea + 6)?))).max(0.0);
        Some((ascent, ascent + descent + gap))
    };
    let (ascent, height) = read().filter(|(a, h)| *a > 0.3 && *h > 0.5 && *h < 3.0).unwrap_or((0.9, 1.17));
    LineMetrics { ascent, height, font: Some(font) }
}

/// Freely licensed fonts and the families they were drawn to match, letter width by letter width.
const TWINS: [(&str, &str); 4] = [("carlito", "calibri"), ("caladea", "cambria"), ("gelasio", "georgia"), ("selawik", "segoeui")];

/// Installed font that matches a PDF font name such as `ABCDEF+Calibri-Bold`.
pub fn match_system(pdf_name: &str) -> Option<u16> {
    let plain = key_of(pdf_name.rsplit('+').next()?);
    let find = |plain: &str| {
        let fits = system_fonts().iter().enumerate().filter(|(_, f)| f.key.len() > 2 && plain.starts_with(&f.key));
        fits.max_by_key(|(_, f)| f.key.len()).map(|(i, _)| i as u16)
    };
    find(&plain).or_else(|| TWINS.iter().find(|(twin, _)| plain.starts_with(twin)).and_then(|(_, family)| find(family)))
}

/// One face of a font collection as a font file of its own.
fn single_face(bytes: &[u8], at: usize) -> Option<Vec<u8>> {
    let count = be16(bytes, at + 4)?;
    let mut out = bytes.get(at..at + 12 + count * 16)?.to_vec();
    for i in 0..count {
        let r = 12 + i * 16;
        let (from, len) = (be32(&out, r + 8)?, be32(&out, r + 12)?);
        out.resize(out.len().next_multiple_of(4), 0);
        let to = out.len() as u32;
        out.extend_from_slice(bytes.get(from..from + len)?);
        out[r + 8..r + 12].copy_from_slice(&to.to_be_bytes());
    }
    Some(out)
}

/// Puts a font file together from its tables.
pub fn font_file(tables: &[(&[u8; 4], Vec<u8>)]) -> Vec<u8> {
    let n = tables.len() as u16;
    let log = 15 - n.leading_zeros() as u16;
    let mut out: Vec<u8> = Vec::new();
    out.extend(0x00010000u32.to_be_bytes());
    out.extend([n, 16 << log, log, n * 16 - (16 << log)].iter().flat_map(|v| v.to_be_bytes()));
    let mut at = 12 + tables.len() * 16;
    let mut sorted: Vec<_> = tables.iter().collect();
    sorted.sort_by_key(|t| t.0);
    let mut body = Vec::new();
    for (tag, data) in sorted {
        let mut padded = data.clone();
        padded.resize(data.len().next_multiple_of(4), 0);
        let sum = padded.chunks(4).fold(0u32, |sum, b| sum.wrapping_add(u32::from_be_bytes([b[0], b[1], b[2], b[3]])));
        out.extend_from_slice(&tag[..]);
        out.extend([sum, at as u32, data.len() as u32].iter().flat_map(|v| v.to_be_bytes()));
        at += padded.len();
        body.extend(padded);
    }
    out.extend(body);
    out
}

/// A character table (format 12) for characters in ascending order.
pub fn char_table(chars: impl Iterator<Item = (char, u16)>) -> Vec<u8> {
    // One group per character.
    let groups: Vec<u8> = chars.flat_map(|(ch, id)| [ch as u32, ch as u32, id as u32]).flat_map(u32::to_be_bytes).collect();
    let mut table: Vec<u8> = [0u16, 1, 3, 10, 0, 12, 12, 0].iter().flat_map(|v| v.to_be_bytes()).collect();
    table.extend([16 + groups.len() as u32, 0, groups.len() as u32 / 12].iter().flat_map(|v| v.to_be_bytes()));
    table.extend(groups);
    table
}

/// A copy of a font file without some of its tables, and with other content for one of them.
fn rebuilt(font: &[u8], drop: &[&[u8; 4]], replace: Option<(&[u8; 4], &[u8])>) -> Vec<u8> {
    let mut out = font.to_vec();
    if out.len() < 12 || out.starts_with(b"ttcf") {
        return out;
    }
    let count = u16::from_be_bytes([out[4], out[5]]) as usize;
    let Some(directory) = font.get(12..12 + count * 16) else { return out };
    let mut kept = 0;
    for record in directory.chunks(16).filter(|r| !drop.iter().any(|d| r[..4] == d[..])) {
        let mut record = record.to_vec();
        if let Some((_, data)) = replace.filter(|(tag, _)| record[..4] == tag[..]) {
            out.resize(out.len().next_multiple_of(4), 0);
            let at = out.len() as u32;
            out.extend_from_slice(data);
            out.resize(out.len().next_multiple_of(4), 0);
            let sum = out[at as usize..].chunks(4).fold(0u32, |sum, b| sum.wrapping_add(u32::from_be_bytes([b[0], b[1], b[2], b[3]])));
            record[4..8].copy_from_slice(&sum.to_be_bytes());
            record[8..12].copy_from_slice(&at.to_be_bytes());
            record[12..16].copy_from_slice(&(data.len() as u32).to_be_bytes());
        }
        out[12 + kept * 16..28 + kept * 16].copy_from_slice(&record);
        kept += 1;
    }
    out[4..6].copy_from_slice(&(kept as u16).to_be_bytes());
    out
}

const BITMAPS: [&[u8; 4]; 5] = [b"EBDT", b"EBLC", b"EBSC", b"bdat", b"bloc"];

/// A copy of a font file without its built-in pictures of small letters (Calibri has them). egui would show
/// those as colourless images instead of drawing the outlines in the colour of the text.
pub fn without_bitmaps(font: &[u8]) -> Vec<u8> {
    rebuilt(font, &BITMAPS, None)
}

/// An installed font prepared for writing into PDFs.
pub struct PdfFace {
    pub bytes: Vec<u8>,
    /// Characters the font has, each with the character to write for it.
    letters: std::collections::HashMap<char, char>,
}

impl PdfFace {
    /// The character to write for `ch`, if the font has it.
    pub fn letter(&self, ch: char) -> Option<char> {
        self.letters.get(&ch).copied()
    }
}

/// Many fonts draw several characters with the same glyph, such as the hyphen and the soft hyphen. PDFium then
/// finds only one of them and writes an empty box for the others, so its copy of the font lists each glyph once.
pub fn pdf_face(font: u16, bold: bool, italic: bool) -> Option<&'static PdfFace> {
    use ab_glyph::Font;
    system_fonts().get(font as usize)?.ready[style_index(bold, italic)]
        .get_or_init(|| {
            let (bytes, face) = system(font, bold, italic)?;
            let mut all: Vec<(char, u16)> = face.codepoint_ids().map(|(id, ch)| (ch, id.0)).filter(|c| c.1 != 0).collect();
            all.sort_unstable();
            let mut first = std::collections::HashMap::new();
            let letters = all.iter().map(|(ch, id)| (*ch, *first.entry(*id).or_insert(*ch))).collect();
            let table = char_table(all.iter().copied().filter(|(ch, id)| first[id] == *ch));
            Some(PdfFace { bytes: rebuilt(bytes, &BITMAPS, Some((b"cmap", &table))), letters })
        })
        .as_ref()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn installed_fonts_are_found_by_pdf_names() {
        let name = |pdf: &str| match_system(pdf).map(|i| system_fonts()[i as usize].name.as_str());
        if system_fonts().iter().any(|f| f.name == "Calibri") {
            assert_eq!(name("ABCDEF+Calibri-Bold"), Some("Calibri"));
            assert_eq!(name("Carlito-Regular"), Some("Calibri"));
        }
        assert_eq!(name("ArialMT"), None);
        assert_eq!(name("TimesNewRomanPSMT"), None);
        for i in 0..system_fonts().len() as u16 {
            assert!(system_ref(i, false, false).is_some(), "{}", system_fonts()[i as usize].name);
        }
    }
}
