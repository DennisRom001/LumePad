//! Preferencias, en `settings.json` junto a la sesión.

use crate::core::{error::Result, session::write_atomic};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::{fs, path::Path};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Dock {
    #[default]
    Top,
    Bottom,
    Left,
    Right,
}

impl Dock {
    pub fn is_vertical(self) -> bool {
        matches!(self, Dock::Left | Dock::Right)
    }
}

pub const MIN_FONT: u8 = 11;
pub const MAX_FONT: u8 = 24;
pub const DEFAULT_FONT: u8 = 14;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub theme: Theme,
    pub dock: Dock,
    pub font_size: u8,
    pub text_line_numbers: bool,
    pub wrap_text: bool,
    pub wrap_code: bool,
    pub check_updates: bool,
    /// Campos de otras versiones: se conservan tal cual.
    #[serde(flatten)]
    extra: Map<String, Value>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: Theme::System,
            dock: Dock::Top,
            font_size: DEFAULT_FONT,
            text_line_numbers: true,
            wrap_text: true,
            wrap_code: false,
            check_updates: true,
            extra: Map::new(),
        }
    }
}

impl Settings {
    /// Un archivo que falta o está dañado equivale a los valores iniciales.
    pub fn load(path: &Path) -> Self {
        let read = fs::read(path).ok();
        let mut settings: Self = read
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        settings.font_size = settings.font_size.clamp(MIN_FONT, MAX_FONT);
        settings
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        let bytes = serde_json::to_vec_pretty(self)?;
        write_atomic(path, [&bytes[..]].into_iter())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_and_survives_damage() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        assert_eq!(Settings::load(&path), Settings::default());
        fs::write(&path, r#"{"theme":"dark","fontSize":99,"futuro":1}"#).unwrap();
        let mut settings = Settings::load(&path);
        assert_eq!(
            (settings.theme, settings.font_size),
            (Theme::Dark, MAX_FONT)
        );
        settings.dock = Dock::Left;
        settings.save(&path).unwrap();
        assert_eq!(Settings::load(&path), settings);
        assert!(fs::read_to_string(&path).unwrap().contains("futuro"));
        fs::write(&path, "{roto").unwrap();
        assert_eq!(Settings::load(&path), Settings::default());
    }
}
