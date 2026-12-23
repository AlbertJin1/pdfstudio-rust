//! Visual theme: palette, fonts and egui style derived from the user's appearance preferences.

use std::sync::{Arc, RwLock};

use egui::{Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Margin, Shadow, Stroke, TextStyle, Vec2};

use crate::prefs::{Accent, Density, Prefs, ThemeMode, Tone};

#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub dark: bool,
    /// Filled controls.
    pub accent: Color32,
    pub accent_hover: Color32,
    /// Text and icons on top of the accent colour.
    pub on_accent: Color32,
    pub accent_soft: Color32,
    /// Accent used for text and icons on the page background.
    pub accent_text: Color32,
    pub bg: Color32,
    pub panel: Color32,
    pub surface: Color32,
    pub surface2: Color32,
    pub border: Color32,
    pub text: Color32,
    pub soft: Color32,
    pub weak: Color32,
    pub danger: Color32,
    pub success: Color32,
    pub success_soft: Color32,
    pub success_border: Color32,
    pub warning: Color32,
    pub canvas: Color32,
    pub btn: Color32,
    pub btn_hover: Color32,
    pub btn_border: Color32,
    pub tone_lavender: Color32,
    pub tone_blue: Color32,
    pub tone_orange: Color32,
    pub tone_green: Color32,
    pub ink_lavender: Color32,
    pub ink_blue: Color32,
    pub ink_orange: Color32,
    pub ink_green: Color32,
}

static PALETTE: RwLock<Option<Palette>> = RwLock::new(None);

pub fn pal() -> Palette {
    PALETTE.read().ok().and_then(|p| *p).unwrap_or_else(|| palette(&Prefs::default(), false))
}

pub fn rgb(c: [u8; 3]) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(l(a.r(), b.r()), l(a.g(), b.g()), l(a.b(), b.b()))
}

const fn hex(v: u32) -> Color32 {
    Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
}

fn luminance(c: Color32) -> f32 {
    let part = |v: u8| {
        let v = v as f32 / 255.0;
        if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * part(c.r()) + 0.7152 * part(c.g()) + 0.0722 * part(c.b())
}

/// Contrast between two colours, from 1 (none) to 21 (black on white).
pub fn contrast(a: Color32, b: Color32) -> f32 {
    let (a, b) = (luminance(a) + 0.05, luminance(b) + 0.05);
    a.max(b) / a.min(b)
}

/// The colour, moved towards `end` until it stands out enough from `ground`.
fn legible(color: Color32, ground: Color32, end: Color32, wanted: f32) -> Color32 {
    (0..=20).map(|i| mix(color, end, i as f32 / 20.0)).find(|c| contrast(*c, ground) >= wanted).unwrap_or(end)
}

/// Text colour for a filled area.
pub fn ink_on(fill: Color32) -> Color32 {
    if contrast(fill, Color32::WHITE) >= 3.0 { Color32::WHITE } else { hex(0x15171f) }
}

/// Gives the greys of a palette the tint the user picked.
fn tint(p: &mut Palette, prefs: &Prefs) {
    if prefs.tone == Tone::Standard {
        return;
    }
    let tone = rgb(prefs.tone_rgb());
    let dark = p.dark;
    let grey = prefs.tone == Tone::Neutral;
    let shade = |c: Color32, light: f32| {
        if grey {
            let l = (0.3 * c.r() as f32 + 0.59 * c.g() as f32 + 0.11 * c.b() as f32).round() as u8;
            return Color32::from_gray(l);
        }
        if !dark {
            return mix(c, tone, light);
        }
        // The tint at the brightness of the grey it replaces, so that the steps between surfaces stay.
        let level = |c: Color32| 0.3 * c.r() as f32 + 0.59 * c.g() as f32 + 0.11 * c.b() as f32;
        let k = level(c) / level(tone).max(24.0);
        let scaled = Color32::from_rgb((tone.r() as f32 * k).min(255.0) as u8, (tone.g() as f32 * k).min(255.0) as u8, (tone.b() as f32 * k).min(255.0) as u8);
        let c = mix(c, scaled, 0.42);
        if prefs.tone == Tone::Midnight { mix(c, Color32::BLACK, 0.42) } else { c }
    };
    p.bg = shade(p.bg, 0.075);
    p.canvas = shade(p.canvas, 0.05);
    p.panel = shade(p.panel, 0.02);
    p.surface = shade(p.surface, 0.012);
    p.surface2 = shade(p.surface2, 0.085);
    p.btn = shade(p.btn, 0.0);
    p.btn_hover = shade(p.btn_hover, 0.07);
    if !prefs.high_contrast {
        p.border = shade(p.border, 0.13);
        p.btn_border = shade(p.btn_border, 0.14);
    }
}

/// Design tokens shared with the Electron build (`index.css` + `ui-refresh.css`).
pub fn palette(prefs: &Prefs, dark: bool) -> Palette {
    let mut p = base(prefs, dark);
    tint(&mut p, prefs);
    p
}

fn base(prefs: &Prefs, dark: bool) -> Palette {
    // Very light colours on white, or very dark ones on black, would make the buttons disappear.
    let accent = legible(rgb(prefs.accent_rgb()), if dark { hex(0x25262f) } else { Color32::WHITE }, if dark { Color32::WHITE } else { Color32::BLACK }, 1.45);
    let on_accent = ink_on(accent);
    let hc = prefs.high_contrast;
    let accent_hover = mix(accent, Color32::BLACK, 0.16);
    if dark {
        let (ink, soft) = match prefs.accent {
            Accent::Violet => (hex(0xaaa2ff), hex(0x302d49)),
            Accent::Blue => (hex(0x82b5ff), hex(0x24364b)),
            Accent::Teal => (hex(0x6bd1d3), hex(0x1d3a3e)),
            Accent::Green => (hex(0x72d8a7), hex(0x203a30)),
            Accent::Rose => (hex(0xff9eb8), hex(0x452a35)),
            Accent::Amber => (hex(0xffc36d), hex(0x423421)),
            _ => (legible(mix(accent, Color32::WHITE, 0.35), hex(0x302d49), Color32::WHITE, 5.0), mix(hex(0x25262f), accent, 0.24)),
        };
        Palette {
            dark,
            accent,
            accent_hover: mix(accent, Color32::WHITE, 0.1),
            on_accent,
            accent_soft: soft,
            accent_text: ink,
            bg: hex(0x1b1c23),
            panel: hex(0x22232c),
            surface: hex(0x25262f),
            surface2: hex(0x2c2e38),
            border: if hc { hex(0x737f90) } else { hex(0x363845) },
            text: if hc { Color32::WHITE } else { hex(0xe8e9f0) },
            soft: if hc { hex(0xe2e7ef) } else { hex(0xb6b9c9) },
            weak: if hc { hex(0xd0d4e0) } else { hex(0x8d91a5) },
            danger: hex(0xe4637a),
            success: hex(0x6fd0a3),
            success_soft: hex(0x202d27),
            success_border: hex(0x36594a),
            warning: hex(0xf0b44c),
            canvas: hex(0x1f2028),
            btn: hex(0x2f313c),
            btn_hover: hex(0x393b49),
            btn_border: if hc { hex(0x9aa7b8) } else { hex(0x494c5c) },
            tone_lavender: hex(0x302b4f),
            tone_blue: hex(0x1f3452),
            tone_orange: hex(0x43301f),
            tone_green: hex(0x1f3a2f),
            ink_lavender: hex(0xc2b9ff),
            ink_blue: hex(0x9cc7ff),
            ink_orange: hex(0xf5b486),
            ink_green: hex(0x8fdcb7),
        }
    } else {
        Palette {
            dark,
            accent,
            accent_hover,
            on_accent,
            accent_soft: mix(Color32::WHITE, accent, 0.10),
            accent_text: legible(accent, Color32::WHITE, Color32::BLACK, 4.5),
            bg: hex(0xf7f8fb),
            panel: Color32::WHITE,
            surface: Color32::WHITE,
            surface2: hex(0xf3f4f8),
            border: if hc { hex(0x7f8b9d) } else { hex(0xe6e8f0) },
            text: if hc { Color32::BLACK } else { hex(0x272b41) },
            soft: if hc { hex(0x1f2433) } else { hex(0x555b72) },
            weak: if hc { hex(0x354255) } else { hex(0x7b8095) },
            danger: hex(0xc4344a),
            success: hex(0x17845b),
            success_soft: hex(0xf1f8f4),
            success_border: hex(0xd6e9df),
            warning: hex(0xa85d09),
            canvas: hex(0xfbfbfe),
            btn: Color32::WHITE,
            btn_hover: hex(0xf5f6fa),
            btn_border: if hc { hex(0x66758a) } else { hex(0xd8dde7) },
            tone_lavender: hex(0xf0edff),
            tone_blue: hex(0xeaf4ff),
            tone_orange: hex(0xfff1e8),
            tone_green: hex(0xe7faf2),
            ink_lavender: hex(0x6d55e0),
            ink_blue: hex(0x2f7fd1),
            ink_orange: hex(0xd1702c),
            ink_green: hex(0x15895f),
        }
    }
}

pub fn is_dark(prefs: &Prefs, ctx: &egui::Context) -> bool {
    match prefs.theme {
        ThemeMode::Light => false,
        ThemeMode::Dark => true,
        ThemeMode::System => ctx.system_theme().map(|t| t == egui::Theme::Dark).unwrap_or(false),
    }
}

pub const BOLD: &str = "bold";
pub const HEAVY: &str = "heavy";
pub const PDF_SANS: &str = "pdf-sans";
pub const PDF_SANS_BOLD: &str = "pdf-sans-bold";
pub const PDF_SANS_ITALIC: &str = "pdf-sans-italic";
pub const PDF_SANS_BOLD_ITALIC: &str = "pdf-sans-bold-italic";
pub const PDF_SERIF: &str = "pdf-serif";
pub const PDF_SERIF_BOLD: &str = "pdf-serif-bold";

pub fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(BOLD.into()))
}

/// Headline weight.
pub fn heavy(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(HEAVY.into()))
}

pub fn install_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let windir = std::env::var_os("WINDIR").map(std::path::PathBuf::from).unwrap_or_else(|| "C:\\Windows".into());
    let read = |name: &str| std::fs::read(windir.join("Fonts").join(name)).ok();
    // Segoe UI on Windows for a native look; the bundled Liberation Sans elsewhere.
    // Segoe UI has more room above its letters than below. Moved up a little they sit level with the icons.
    let level = |bytes: Vec<u8>| {
        let mut font = FontData::from_owned(bytes);
        font.tweak.y_offset_factor = -0.075;
        Arc::new(font)
    };
    let regular = read("segoeui.ttf").unwrap_or_else(|| crate::fonts::SANS_REGULAR.to_vec());
    let semibold = read("seguisb.ttf").or_else(|| read("segoeuib.ttf")).unwrap_or_else(|| crate::fonts::SANS_BOLD.to_vec());
    fonts.font_data.insert("ui-regular".into(), level(regular));
    fonts.font_data.insert("ui-bold".into(), level(semibold));
    let strong = read("segoeuib.ttf").unwrap_or_else(|| crate::fonts::SANS_BOLD.to_vec());
    fonts.font_data.insert("ui-heavy".into(), level(strong));
    let mut heavy_family = vec!["ui-heavy".to_string()];
    heavy_family.extend(fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default());
    fonts.families.insert(FontFamily::Name(HEAVY.into()), heavy_family);
    for (name, bytes) in [
        (PDF_SANS, crate::fonts::SANS_REGULAR),
        (PDF_SANS_BOLD, crate::fonts::SANS_BOLD),
        (PDF_SANS_ITALIC, crate::fonts::SANS_ITALIC),
        (PDF_SANS_BOLD_ITALIC, crate::fonts::SANS_BOLD_ITALIC),
        (PDF_SERIF, crate::fonts::SERIF_REGULAR),
        (PDF_SERIF_BOLD, crate::fonts::SERIF_BOLD),
    ] {
        fonts.font_data.insert(name.into(), Arc::new(FontData::from_static(bytes)));
    }
    // Symbol/emoji fallbacks from egui's defaults stay behind the UI font.
    let fallbacks: Vec<String> = fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    let mut proportional = vec!["ui-regular".to_string()];
    proportional.extend(fallbacks.iter().cloned());
    fonts.families.insert(FontFamily::Proportional, proportional);
    let mut bold_family = vec!["ui-bold".to_string()];
    bold_family.extend(fallbacks.iter().cloned());
    fonts.families.insert(FontFamily::Name(BOLD.into()), bold_family);
    for name in [PDF_SANS, PDF_SANS_BOLD, PDF_SANS_ITALIC, PDF_SANS_BOLD_ITALIC, PDF_SERIF, PDF_SERIF_BOLD] {
        let mut family = vec![name.to_string()];
        family.extend(fallbacks.iter().cloned());
        fonts.families.insert(FontFamily::Name(name.into()), family);
    }
    ctx.set_fonts(fonts);
}

/// Slim rounded handle without a track, in a strip of its own next to the content.
fn scroll_style(strong: bool) -> egui::style::ScrollStyle {
    egui::style::ScrollStyle {
        floating: true,
        foreground_color: true,
        bar_width: 7.0,
        floating_width: 5.0,
        floating_allocated_width: 12.0,
        bar_outer_margin: 2.0,
        handle_min_length: 36.0,
        dormant_background_opacity: 0.0,
        active_background_opacity: 0.0,
        interact_background_opacity: 0.0,
        dormant_handle_opacity: if strong { 0.6 } else { 0.2 },
        active_handle_opacity: if strong { 0.7 } else { 0.3 },
        interact_handle_opacity: if strong { 0.9 } else { 0.42 },
        ..egui::style::ScrollStyle::solid()
    }
}

/// Puts the scroll bar into the empty margin right of the content, `reach` points outside it, so that nothing moves when
/// the bar appears. A negative reach keeps it inside, for content that leaves the room itself.
pub fn bar_in_margin(ui: &mut egui::Ui, reach: f32) {
    let scroll = &mut ui.spacing_mut().scroll;
    scroll.floating_allocated_width = 0.0;
    scroll.bar_outer_margin = -reach;
}

/// For a scrolling box within one that uses [`bar_in_margin`].
pub fn bar_inside(ui: &mut egui::Ui) {
    let scroll = &mut ui.spacing_mut().scroll;
    scroll.floating_allocated_width = 12.0;
    scroll.bar_outer_margin = 2.0;
}

pub fn apply(ctx: &egui::Context, prefs: &Prefs, dark: bool) {
    super::anim::set_reduced(prefs.reduce_motion);
    let p = palette(prefs, dark);
    if let Ok(mut slot) = PALETTE.write() {
        *slot = Some(p);
    }
    let compact = prefs.density == Density::Compact;
    let scale = prefs.font_scale.factor();
    ctx.all_styles_mut(|style| {
        style.text_styles = [
            (TextStyle::Small, FontId::proportional(11.5)),
            (TextStyle::Body, FontId::proportional(13.5)),
            (TextStyle::Button, FontId::proportional(13.5)),
            (TextStyle::Heading, FontId::new(21.0, FontFamily::Name(BOLD.into()))),
            (TextStyle::Monospace, FontId::monospace(12.5)),
        ]
        .into();
        style.spacing.item_spacing = if compact { Vec2::new(6.0, 5.0) } else { Vec2::new(8.0, 7.0) };
        style.spacing.button_padding = if compact { Vec2::new(9.0, 4.0) } else { Vec2::new(12.0, 6.0) };
        style.spacing.interact_size = Vec2::new(36.0, if compact { 28.0 } else { 32.0 });
        style.spacing.menu_margin = Margin::same(6);
        style.spacing.window_margin = Margin::same(18);
        style.spacing.combo_height = 320.0;
        style.spacing.slider_width = 170.0;
        style.spacing.scroll = scroll_style(prefs.high_contrast);
        style.animation_time = if prefs.reduce_motion { 0.0 } else { 0.12 };
        style.interaction.tooltip_delay = 0.35;

        let v = &mut style.visuals;
        *v = if dark { egui::Visuals::dark() } else { egui::Visuals::light() };
        v.dark_mode = dark;
        v.panel_fill = p.bg;
        v.window_fill = p.surface;
        v.window_stroke = Stroke::new(1.0, p.border);
        v.window_corner_radius = CornerRadius::same(18);
        v.menu_corner_radius = CornerRadius::same(10);
        v.window_shadow = Shadow { offset: [0, 10], blur: 34, spread: 0, color: Color32::from_black_alpha(if dark { 120 } else { 38 }) };
        v.popup_shadow = Shadow { offset: [0, 6], blur: 18, spread: 0, color: Color32::from_black_alpha(if dark { 110 } else { 30 }) };
        v.extreme_bg_color = if dark { mix(p.surface, Color32::BLACK, 0.22) } else { Color32::WHITE };
        v.faint_bg_color = p.surface2;
        v.hyperlink_color = p.accent_text;
        v.selection.bg_fill = p.accent.gamma_multiply(if dark { 0.55 } else { 0.3 });
        v.selection.stroke = Stroke::new(1.0, p.accent);
        v.override_text_color = Some(p.text);
        v.weak_text_color = Some(p.weak);
        v.error_fg_color = p.danger;
        v.warn_fg_color = p.warning;
        let radius = CornerRadius::same(9);
        v.widgets.noninteractive.bg_fill = p.surface;
        v.widgets.noninteractive.weak_bg_fill = p.surface;
        v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, p.border);
        v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, p.text);
        v.widgets.noninteractive.corner_radius = radius;
        v.widgets.inactive.bg_fill = p.surface2;
        v.widgets.inactive.weak_bg_fill = p.btn;
        v.widgets.inactive.bg_stroke = Stroke::new(1.0, p.btn_border);
        v.widgets.inactive.fg_stroke = Stroke::new(1.0, p.text);
        v.widgets.inactive.corner_radius = radius;
        v.widgets.hovered.bg_fill = mix(p.surface2, p.accent, 0.10);
        v.widgets.hovered.weak_bg_fill = mix(p.surface2, p.accent, 0.10);
        v.widgets.hovered.bg_stroke = Stroke::new(1.0, p.accent.gamma_multiply(0.7));
        v.widgets.hovered.fg_stroke = Stroke::new(1.5, p.text);
        v.widgets.hovered.corner_radius = radius;
        v.widgets.hovered.expansion = 0.0;
        v.widgets.active.bg_fill = mix(p.surface2, p.accent, 0.2);
        v.widgets.active.weak_bg_fill = mix(p.surface2, p.accent, 0.2);
        v.widgets.active.bg_stroke = Stroke::new(1.0, p.accent);
        v.widgets.active.fg_stroke = Stroke::new(1.5, p.text);
        v.widgets.active.corner_radius = radius;
        v.widgets.open.bg_fill = p.surface2;
        v.widgets.open.weak_bg_fill = p.surface2;
        v.widgets.open.bg_stroke = Stroke::new(1.0, p.accent);
        v.widgets.open.corner_radius = radius;
        v.slider_trailing_fill = true;
    });
    // Accessible text size: scale the whole UI.
    let wanted = scale;
    if (ctx.zoom_factor() - wanted).abs() > 0.001 {
        ctx.set_zoom_factor(wanted);
    }
}
