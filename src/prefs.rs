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
    Blue,
    Teal,
    Green,
    Rose,
    Amber,
}

impl Accent {
    pub const ALL: [Accent; 6] = [Accent::Violet, Accent::Blue, Accent::Teal, Accent::Green, Accent::Rose, Accent::Amber];
    pub fn label(self) -> &'static str {
        match self {
            Accent::Violet => "Violet",
            Accent::Blue => "Ocean blue",
            Accent::Teal => "Teal",
            Accent::Green => "Emerald",
            Accent::Rose => "Rose",
            Accent::Amber => "Amber",
        }
    }
    pub fn rgb(self) -> [u8; 3] {
        match self {
            Accent::Violet => [0x67, 0x57, 0xd9],
            Accent::Blue => [0x24, 0x69, 0xc7],
            Accent::Teal => [0x08, 0x7f, 0x8c],
            Accent::Green => [0x17, 0x84, 0x5b],
            Accent::Rose => [0xc1, 0x3e, 0x69],
            Accent::Amber => [0xa8, 0x5d, 0x09],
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
    pub font_scale: FontScale,
    pub density: Density,
    pub high_contrast: bool,
    pub reduce_motion: bool,
    pub hide_guide: bool,
    pub confirm_delete: bool,
    pub image_format: ImageFormatChoice,
    pub image_quality: u8,
    pub image_dpi: u32,
    pub last_export_folder: String,
    pub open_after_export: bool,
    pub sidebar_collapsed: bool,
    pub editor_snap: bool,
    pub editor_rulers: bool,
    pub ocr_language: String,
}

impl Default for Prefs {
    fn default() -> Self {
        Self {
            theme: ThemeMode::System,
            accent: Accent::Violet,
            font_scale: FontScale::Standard,
            density: Density::Comfortable,
            high_contrast: false,
            reduce_motion: false,
            hide_guide: false,
            confirm_delete: true,
            image_format: ImageFormatChoice::Png,
            image_quality: 92,
            image_dpi: 150,
            last_export_folder: String::new(),
            open_after_export: true,
            sidebar_collapsed: false,
            editor_snap: true,
            editor_rulers: true,
            ocr_language: "eng".into(),
        }
    }
}

impl Prefs {
    fn path() -> std::path::PathBuf {
        crate::paths::file("settings.json")
    }

    pub fn load() -> Self {
        let mut prefs: Prefs = std::fs::read(Self::path()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        prefs.image_quality = prefs.image_quality.clamp(40, 100);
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
