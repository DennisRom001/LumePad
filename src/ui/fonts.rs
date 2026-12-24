//! Tipografía de la app. Va dentro del ejecutable: se ve igual en los tres sistemas.
//!
//! Solo los emojis y los alfabetos que no cubren estas fuentes usan las del sistema.

use iced::{
    advanced::graphics::text::{
        cosmic_text::{fontdb::Source, Buffer, LayoutGlyph, Metrics, Shaping, Wrap},
        font_system, to_attributes,
    },
    font::{Family, Weight},
    Font,
};
use std::sync::{Arc, Once};

const fn font(family: &'static str, weight: Weight) -> Font {
    Font {
        family: Family::Name(family),
        weight,
        ..Font::DEFAULT
    }
}

/// Interfaz, notas y Markdown.
pub const UI: Font = font("Inter", Weight::Normal);
/// Botones y pestaña activa.
pub const UI_MEDIUM: Font = font("Inter", Weight::Medium);
/// Títulos y negritas.
pub const UI_SEMIBOLD: Font = font("Inter", Weight::Semibold);
/// Código, datos y números de línea.
pub const MONO: Font = font("JetBrains Mono", Weight::Normal);
/// Número de la línea activa.
pub const MONO_SEMIBOLD: Font = font("JetBrains Mono", Weight::Semibold);

/// Tamaños de la interfaz, en píxeles lógicos.
pub mod size {
    pub const TITLE: f32 = 14.5;
    pub const TAB: f32 = 13.5;
    pub const BODY: f32 = 13.0;
    pub const SMALL: f32 = 12.0;
}

static FILES: [&[u8]; 5] = [
    include_bytes!("../../assets/fonts/Inter-Regular.ttf"),
    include_bytes!("../../assets/fonts/Inter-Medium.ttf"),
    include_bytes!("../../assets/fonts/Inter-SemiBold.ttf"),
    include_bytes!("../../assets/fonts/JetBrainsMono-Regular.ttf"),
    include_bytes!("../../assets/fonts/JetBrainsMono-SemiBold.ttf"),
];

/// Registra las fuentes. Se llama antes de abrir la ventana.
///
/// No usa `Application::font` porque copia cada archivo a la memoria; así se leen
/// directamente del ejecutable.
pub fn load() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        let mut fonts = font_system().write().expect("fuentes");
        let db = fonts.raw().db_mut();
        for file in FILES {
            db.load_font_source(Source::Binary(Arc::new(file)));
        }
        db.set_sans_serif_family("Inter");
        db.set_monospace_family("JetBrains Mono");
    });
}

/// Recorta un texto a un ancho, con puntos suspensivos si no cabe.
pub fn fit(content: &str, font: Font, size: f32, max: f32) -> String {
    let mut fonts = font_system().write().expect("fuentes");
    let mut buffer = Buffer::new_empty(Metrics::new(size, size));
    let attrs = to_attributes(font);
    let spans = [(content, attrs.clone())];
    buffer.set_wrap(fonts.raw(), Wrap::None);
    buffer.set_rich_text(fonts.raw(), spans, &attrs, Shaping::Advanced, None);
    buffer.shape_until_scroll(fonts.raw(), false);
    let Some(run) = buffer.layout_runs().next().filter(|r| r.line_w > max) else {
        return content.to_owned();
    };
    let fits = |g: &&LayoutGlyph| g.x + g.w <= max - size;
    let end = run.glyphs.iter().take_while(fits).map(|g| g.end).max();
    format!("{}…", content[..end.unwrap_or(0)].trim_end())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_titles_end_in_an_ellipsis() {
        load();
        assert_eq!(fit("notas.txt", UI, 13.5, 150.0), "notas.txt");
        let short = fit(&"informe ñandú 👩‍👩‍👧 ".repeat(9), UI, 13.5, 150.0);
        assert!(short.starts_with("informe ñandú") && short.ends_with('…'));
        assert!(short.chars().count() < 30);
    }
}
