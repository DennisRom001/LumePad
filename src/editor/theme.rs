//! Colores del editor.

use iced::{color, Color};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Palette {
    pub dark: bool,
    pub background: Color,
    pub text: Color,
    pub gutter: Color,
    pub line_active: Color,
    pub selection: Color,
    pub matches: Color,
    pub match_active: Color,
    pub scrollbar: Color,
    pub danger: Color,
    pub keyword: Color,
    pub control: Color,
    pub string: Color,
    pub number: Color,
    pub function: Color,
    pub property: Color,
    pub comment: Color,
}

pub const LIGHT: Palette = Palette {
    dark: false,
    background: color!(0xfaf9f5),
    text: color!(0x1d1e1b),
    gutter: color!(0x85867d),
    line_active: color!(0x282a22, 0.035),
    selection: color!(0xcfe6d8),
    matches: color!(0xf5e2b8),
    match_active: color!(0xefb74a),
    scrollbar: color!(0x8b8d84),
    danger: color!(0xb3372b),
    keyword: color!(0x1f5a8f),
    control: color!(0x84369a),
    string: color!(0xa02c1f),
    number: color!(0x97530a),
    function: color!(0x7a4d1a),
    property: color!(0x24586b),
    comment: color!(0x6d6e66),
};

pub const DARK: Palette = Palette {
    dark: true,
    background: color!(0x1f201d),
    text: color!(0xeeede7),
    gutter: color!(0x7b7c73),
    line_active: color!(0xffffff, 0.035),
    selection: color!(0x2b4a39),
    matches: color!(0x5e4d26),
    match_active: color!(0x93701f),
    scrollbar: color!(0x77786f),
    danger: color!(0xf0897c),
    keyword: color!(0x82b4e0),
    control: color!(0xcf9be0),
    string: color!(0xeb9d8b),
    number: color!(0xe6b673),
    function: color!(0xe3c58d),
    property: color!(0x93c9d6),
    comment: color!(0x92938a),
};
