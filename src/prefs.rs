//! User preferences, persisted as JSON in the per-user data folder.

use serde::{Deserialize, Serialize};

use crate::pdf::images::ImageFormatChoice;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum ThemeMode {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Accent {
    #[default]
    Violet,
    Indigo,
    Blue,
    Sky,
    Teal,
    Green,
    Lime,
    Amber,
    Orange,
    Red,
    Rose,
    Pink,
    Purple,
    Slate,
    /// The colour in [`Prefs::custom_accent`].
    Custom,
}

impl Accent {
    /// The ready-made colours.
    pub const ALL: [Accent; 14] = [Accent::Violet, Accent::Indigo, Accent::Blue, Accent::Sky, Accent::Teal, Accent::Green, Accent::Lime, Accent::Amber, Accent::Orange, Accent::Red, Accent::Rose, Accent::Pink, Accent::Purple, Accent::Slate];
    pub fn label(self) -> &'static str {
        match self {
            Accent::Violet => "Violet",
            Accent::Indigo => "Indigo",
            Accent::Blue => "Ocean blue",
            Accent::Sky => "Sky",
            Accent::Teal => "Teal",
            Accent::Green => "Emerald",
            Accent::Lime => "Lime",
            Accent::Amber => "Amber",
            Accent::Orange => "Orange",
            Accent::Red => "Red",
            Accent::Rose => "Rose",
            Accent::Pink => "Pink",
            Accent::Purple => "Purple",
            Accent::Slate => "Slate",
            Accent::Custom => "Custom",
        }
    }
    /// Colour of a ready-made accent.
    pub fn rgb(self) -> [u8; 3] {
        match self {
            Accent::Indigo => [0x43, 0x53, 0xc9],
            Accent::Blue => [0x24, 0x69, 0xc7],
            Accent::Sky => [0x0b, 0x7c, 0xb5],
            Accent::Teal => [0x08, 0x7f, 0x8c],
            Accent::Green => [0x17, 0x84, 0x5b],
            Accent::Lime => [0x5c, 0x7d, 0x0e],
            Accent::Amber => [0xa8, 0x5d, 0x09],
            Accent::Orange => [0xc4, 0x50, 0x1b],
            Accent::Red => [0xc5, 0x30, 0x3c],
            Accent::Rose => [0xc1, 0x3e, 0x69],
            Accent::Pink => [0xb8, 0x37, 0x9b],
            Accent::Purple => [0x8b, 0x45, 0xc9],
            Accent::Slate => [0x55, 0x65, 0x7d],
            Accent::Violet | Accent::Custom => [0x67, 0x57, 0xd9],
        }
    }
}

/// Tint of windows, panels and cards, on top of the light or dark theme.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Tone {
    #[default]
    Standard,
    Neutral,
    Ocean,
    Lagoon,
    Forest,
    Sand,
    Blush,
    Plum,
    Midnight,
    /// The colour in [`Prefs::custom_tone`].
    Custom,
}

impl Tone {
    pub const ALL: [Tone; 9] = [Tone::Standard, Tone::Neutral, Tone::Ocean, Tone::Lagoon, Tone::Forest, Tone::Sand, Tone::Blush, Tone::Plum, Tone::Midnight];
    pub fn label(self) -> &'static str {
        match self {
            Tone::Standard => "Standard",
            Tone::Neutral => "Neutral",
            Tone::Ocean => "Ocean",
            Tone::Lagoon => "Lagoon",
            Tone::Forest => "Forest",
            Tone::Sand => "Sand",
            Tone::Blush => "Blush",
            Tone::Plum => "Plum",
            Tone::Midnight => "Midnight",
            Tone::Custom => "Custom",
        }
    }
    pub fn rgb(self) -> [u8; 3] {
        match self {
            Tone::Neutral => [0x80, 0x80, 0x80],
            Tone::Ocean => [0x1f, 0x6f, 0xd0],
            Tone::Lagoon => [0x12, 0x8c, 0x8f],
            Tone::Forest => [0x2b, 0x8a, 0x55],
            Tone::Sand => [0xb8, 0x84, 0x34],
            Tone::Blush => [0xcf, 0x54, 0x78],
            Tone::Plum => [0x8a, 0x4f, 0xd0],
            Tone::Midnight => [0x2c, 0x46, 0xa8],
            Tone::Standard | Tone::Custom => [0x5b, 0x64, 0x78],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum FontScale {
    #[default]
    Standard,
    Large,
    XLarge,
}

impl FontScale {
    pub fn factor(self) -> f32 {
        match self {
            FontScale::Standard => 1.0,
            FontScale::Large => 1.12,
            FontScale::XLarge => 1.25,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            FontScale::Standard => "Standard",
            FontScale::Large => "Large",
            FontScale::XLarge => "Extra large",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Density {
    #[default]
    Comfortable,
    Compact,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Prefs {
    pub theme: ThemeMode,
    pub accent: Accent,
    pub custom_accent: [u8; 3],
    pub tone: Tone,
    pub custom_tone: [u8; 3],
    /// Colours the user kept for later.
    pub my_colors: Vec<[u8; 3]>,
    pub font_scale: FontScale,
    pub density: Density,
    pub high_contrast: bool,
    pub reduce_motion: bool,
    pub show_splash: bool,
    pub hide_guide: bool,
    /// The tour has been shown at least once.
    pub tour_seen: bool,
    pub confirm_delete: bool,
    pub image_format: ImageFormatChoice,
    pub image_quality: u8,
    pub image_dpi: u32,
    pub last_export_folder: String,
    pub open_after_export: bool,
    pub sidebar_collapsed: bool,
    /// Width and visibility of side panels.
    pub panels: std::collections::BTreeMap<String, crate::ui::dock::PanelState>,
    pub editor_snap: bool,
    pub editor_rulers: bool,
    pub ocr_language: String,
}

/// How many own colours are kept.
pub const MAX_COLORS: usize = 14;

impl Default for Prefs {
    fn default() -> Self {
        Self {
            theme: ThemeMode::System,
            accent: Accent::Violet,
            custom_accent: [0x1f, 0x8a, 0xc0],
            tone: Tone::Standard,
            custom_tone: [0x3a, 0x7c, 0xa5],
            my_colors: Vec::new(),
            font_scale: FontScale::Standard,
            density: Density::Comfortable,
            high_contrast: false,
            reduce_motion: false,
            show_splash: true,
            hide_guide: false,
            tour_seen: false,
            confirm_delete: true,
            image_format: ImageFormatChoice::Png,
            image_quality: 92,
            image_dpi: 150,
            last_export_folder: String::new(),
            open_after_export: true,
            sidebar_collapsed: false,
            panels: Default::default(),
            editor_snap: true,
            editor_rulers: true,
            ocr_language: "eng".into(),
        }
    }
}

impl Prefs {
    pub fn accent_rgb(&self) -> [u8; 3] {
        if self.accent == Accent::Custom { self.custom_accent } else { self.accent.rgb() }
    }

    pub fn tone_rgb(&self) -> [u8; 3] {
        if self.tone == Tone::Custom { self.custom_tone } else { self.tone.rgb() }
    }

    fn path() -> std::path::PathBuf {
        crate::paths::file("settings.json")
    }

    /// Reads what it can: one value that this version does not know must not reset all the others.
    fn parse(bytes: &[u8]) -> Self {
        if let Ok(prefs) = serde_json::from_slice(bytes) {
            return prefs;
        }
        let mut good = serde_json::Map::new();
        if let Ok(serde_json::Value::Object(saved)) = serde_json::from_slice(bytes) {
            for (key, value) in saved {
                let single = serde_json::Map::from_iter([(key.clone(), value.clone())]);
                if serde_json::from_value::<Prefs>(single.into()).is_ok() {
                    good.insert(key, value);
                }
            }
        }
        serde_json::from_value(good.into()).unwrap_or_default()
    }

    pub fn load() -> Self {
        let mut prefs = match std::fs::read(Self::path()) {
            Ok(bytes) => Self::parse(&bytes),
            // First start: version 3 may have been used on this computer.
            Err(_) => {
                let taken = crate::legacy::import(&crate::paths::data_dir());
                // Without a file the import is tried again next time, so it is only skipped for good where there is no version 3.
                let used = crate::paths::data_dir().join("Local Storage").exists();
                let prefs = taken.clone().unwrap_or_default();
                if taken.is_some() || !used {
                    prefs.save();
                }
                prefs
            }
        };
        prefs.image_quality = prefs.image_quality.clamp(40, 100);
        prefs.my_colors.truncate(MAX_COLORS);
        prefs.panels.retain(|_, p| p.width.is_finite());
        if ![96, 150, 200, 300].contains(&prefs.image_dpi) {
            prefs.image_dpi = 150;
        }
        prefs
    }

    pub fn save(&self) {
        if let Ok(json) = serde_json::to_vec_pretty(self) {
            let _ = crate::paths::write_atomic(&Self::path(), &json);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_values_keep_the_rest() {
        let prefs = Prefs::parse(br#"{"accent":"glitter","theme":"dark","image_dpi":300,"tone":"ocean"}"#);
        assert!(prefs.accent == Accent::Violet && prefs.theme == ThemeMode::Dark && prefs.image_dpi == 300 && prefs.tone == Tone::Ocean);
        assert!(Prefs::parse(b"broken").image_dpi == 150);
    }
}
