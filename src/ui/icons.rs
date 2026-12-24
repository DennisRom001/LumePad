//! Iconos de Lucide (licencia ISC) como SVG dentro del ejecutable.

use iced::{
    widget::{svg, Svg},
    Color, Theme,
};

macro_rules! icons {
    ($($name:ident = $file:literal),* $(,)?) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum Icon { $($name),* }

        impl Icon {
            pub const ALL: &'static [Icon] = &[$(Icon::$name),*];

            fn bytes(self) -> &'static [u8] {
                match self {
                    $(Icon::$name => include_bytes!(concat!("../../assets/icons/ui/", $file, ".svg"))),*
                }
            }
        }
    };
}

icons! {
    ArrowDown = "arrow-down",
    ArrowUp = "arrow-up",
    CaseSensitive = "case-sensitive",
    ChevronRight = "chevron-right",
    Close = "x",
    Code = "file-code-2",
    Data = "braces",
    Download = "file-down",
    Log = "scroll-text",
    Minus = "minus",
    New = "plus",
    Regex = "regex",
    Reload = "rotate-cw",
    Replace = "replace",
    ReplaceAll = "replace-all",
    Save = "save",
    Search = "search",
    Settings = "settings",
    Text = "file-text",
    Wrap = "wrap-text",
}

/// Un icono cuadrado de un solo color.
pub fn icon<'a>(icon: Icon, size: f32, color: Color) -> Svg<'a, Theme> {
    svg(svg::Handle::from_memory(icon.bytes()))
        .width(size)
        .height(size)
        // El dibujo toma solo el tono; la transparencia va aparte.
        .opacity(color.a)
        .style(move |_, _| svg::Style {
            color: Some(Color { a: 1.0, ..color }),
        })
}
