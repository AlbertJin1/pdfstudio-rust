//! Bundled fonts (Liberation, SIL Open Font License — metric-compatible with Arial/Helvetica and Times New Roman).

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

/// Looks for an installed system font file (Windows Fonts folder first) by common file names.
pub fn find_system_font(family: &str, bold: bool, italic: bool) -> Option<std::path::PathBuf> {
    let family = family.to_lowercase();
    let base: &[&str] = if family.contains("times") {
        &["times", "timesbd", "timesi", "timesbi"]
    } else if family.contains("calibri") {
        &["calibri", "calibrib", "calibrii", "calibriz"]
    } else if family.contains("cambria") {
        &["cambria", "cambriab", "cambriai", "cambriaz"]
    } else if family.contains("courier") {
        &["cour", "courbd", "couri", "courbi"]
    } else if family.contains("verdana") {
        &["verdana", "verdanab", "verdanai", "verdanaz"]
    } else if family.contains("tahoma") {
        &["tahoma", "tahomabd", "tahoma", "tahomabd"]
    } else if family.contains("segoe") {
        &["segoeui", "segoeuib", "segoeuii", "segoeuiz"]
    } else if family.contains("georgia") {
        &["georgia", "georgiab", "georgiai", "georgiaz"]
    } else if family.contains("arial") || family.contains("helvetica") {
        &["arial", "arialbd", "ariali", "arialbi"]
    } else {
        return None;
    };
    let index = match (bold, italic) {
        (false, false) => 0,
        (true, false) => 1,
        (false, true) => 2,
        (true, true) => 3,
    };
    let windir = std::env::var_os("WINDIR").map(std::path::PathBuf::from).unwrap_or_else(|| "C:\\Windows".into());
    let candidate = windir.join("Fonts").join(format!("{}.ttf", base[index]));
    candidate.exists().then_some(candidate)
}
