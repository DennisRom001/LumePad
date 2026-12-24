//! Colores de la interfaz, los mismos de la v0.1.0.

use crate::{
    core::lang::Family,
    editor::theme::{Palette, DARK as DARK_TEXT, LIGHT as LIGHT_TEXT},
};
use iced::{color, Color};

#[derive(Debug, Clone, Copy)]
pub struct Colors {
    pub dark: bool,
    pub bg: Color,
    pub surface: Color,
    pub surface_2: Color,
    pub card: Color,
    pub bar: Color,
    pub line: Color,
    pub grid: Color,
    pub fg: Color,
    pub muted: Color,
    pub accent: Color,
    pub accent_ink: Color,
    pub pill: Color,
    pub pill_fg: Color,
    pub danger: Color,
    pub switch_off: Color,
    pub edge: Color,
    pub selection: Color,
    pub text: Palette,
}

pub static LIGHT: Colors = Colors {
    dark: false,
    bg: color!(0xeceee9),
    surface: color!(0xffffff),
    surface_2: color!(0xf1f1ec),
    card: color!(0xfaf9f5),
    bar: color!(0xf5f1e6),
    line: color!(0xdbdcd4),
    grid: color!(0xdcdfd7),
    fg: color!(0x1d1e1b),
    muted: color!(0x5f6059),
    accent: color!(0x2e9e6b),
    accent_ink: color!(0x1f6f4a),
    pill: color!(0x3ddc84),
    pill_fg: color!(0x0e2a1a),
    danger: color!(0xb3372b),
    switch_off: color!(0x8b8d84),
    edge: color!(0x8b8d84),
    selection: color!(0xcfe6d8),
    text: LIGHT_TEXT,
};

pub static DARK: Colors = Colors {
    dark: true,
    bg: color!(0x161715),
    surface: color!(0x2a2a27),
    surface_2: color!(0x32322e),
    card: color!(0x1f201d),
    bar: color!(0x1c1d1a),
    line: color!(0x383934),
    grid: color!(0x1f201d),
    fg: color!(0xeeede7),
    muted: color!(0xa9a89f),
    accent: color!(0x2e9e6b),
    accent_ink: color!(0x6fd3a2),
    pill: color!(0x3ddc84),
    pill_fg: color!(0x0e2a1a),
    danger: color!(0xf0897c),
    switch_off: color!(0x6d6e66),
    edge: color!(0x77786f),
    selection: color!(0x2b4a39),
    text: DARK_TEXT,
};

impl Colors {
    /// Franja de la nota y color de su texto, según el tipo de archivo.
    pub fn head(&self, family: Family) -> (Color, Color) {
        match (family, self.dark) {
            (Family::Text, false) => (color!(0xf5e2b8), color!(0x49390f)),
            (Family::Text, true) => (color!(0x5e4d26), color!(0xf9e8c2)),
            (Family::Data, false) => (color!(0x2c3e50), Color::WHITE),
            (Family::Data, true) => (color!(0x3a5066), Color::WHITE),
            (Family::Code, false) => (color!(0x2b5b84), Color::WHITE),
            (Family::Code, true) => (color!(0x2f638f), Color::WHITE),
            (Family::Log, _) => (color!(0x2e9e6b), color!(0x06140d)),
        }
    }
}
