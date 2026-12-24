//! Muestra y medidas de la tipografía.
//!
//! `cargo run --release --example type_lab` abre la muestra;
//! con `--measure` escribe nitidez, pesos, alineación y cobertura.
//! `LAB_SCALE=0.8` multiplica la escala de la pantalla; `LAB_DARK=1` usa el tema oscuro.

use iced::{
    advanced::{
        graphics::text::{
            cosmic_text::{Buffer, Metrics, Shaping, Wrap},
            font_system, to_attributes, Raw, Renderer as _,
        },
        renderer::Headless,
        widget::Id,
        Renderer as _,
    },
    border,
    font::Weight,
    futures::executor::block_on,
    widget::{button, column, container, row, space, text},
    window, Alignment, Border, Color, Element, Fill, Font, Pixels, Point, Rectangle, Renderer,
    Size, Task,
};
use lume_pad::{
    core::lang,
    editor::{editor, theme, Action, Document},
    ui::{
        fonts::{self, size},
        icons::{icon, Icon},
    },
};
use std::sync::Arc;

fn shape(content: &str, font: Font, px: f32) -> Arc<Buffer> {
    let mut fonts = font_system().write().unwrap();
    let fonts = fonts.raw();
    let mut buffer = Buffer::new_empty(Metrics::new(px, (px * 1.65).round()));
    buffer.set_wrap(fonts, Wrap::None);
    let attrs = to_attributes(font);
    buffer.set_rich_text(
        fonts,
        [(content, attrs.clone())],
        &attrs,
        Shaping::Advanced,
        None,
    );
    buffer.shape_until_scroll(fonts, false);
    Arc::new(buffer)
}

/// Tinta de cada píxel, de 0 a 1.
fn ink(content: &str, font: Font, px: f32, scale: f32) -> Vec<f32> {
    let mut renderer: Renderer =
        block_on(<Renderer as Headless>::new(font, Pixels(px), None)).unwrap();
    let buffer = shape(content, font, px);
    let (w, h) = (900.0, 60.0);
    let area = Rectangle::with_size(Size::new(w, h));
    renderer.with_layer(area, |r| {
        r.fill_raw(Raw {
            buffer: Arc::downgrade(&buffer),
            position: Point::new(4.0, 8.0),
            color: Color::BLACK,
            clip_bounds: area,
        });
    });
    let size = Size::new((w * scale) as u32, (h * scale) as u32);
    let pixels = renderer.screenshot(size, scale, Color::WHITE);
    pixels
        .chunks(4)
        .map(|p| 1.0 - p[1] as f32 / 255.0)
        .collect()
}

fn measure() {
    const PANGRAM: &str = "El veloz murciélago hindú comía feliz cardillo y kiwi 0123456789";
    let named = |name, weight| Font {
        weight,
        ..Font::with_name(name)
    };
    let set = [
        ("Segoe UI (antes)", named("Segoe UI", Weight::Normal)),
        ("Inter Regular", fonts::UI),
        ("Inter Medium", fonts::UI_MEDIUM),
        ("Inter SemiBold", fonts::UI_SEMIBOLD),
        (
            "Cascadia Code (antes)",
            named("Cascadia Code", Weight::Normal),
        ),
        ("JetBrains Mono Regular", fonts::MONO),
        ("JetBrains Mono SemiBold", fonts::MONO_SEMIBOLD),
    ];
    let scales = [1.0, 1.25, 1.5, 2.0];
    println!(
        "Nitidez a 14 px: % de la tinta en píxeles llenos (>= 75 %)   100 / 125 / 150 / 200 %"
    );
    for (name, font) in set {
        let values = scales.map(|s| {
            let ink = ink(PANGRAM, font, 14.0, s);
            let total: f32 = ink.iter().sum();
            100.0 * ink.iter().filter(|v| **v >= 0.75).sum::<f32>() / total
        });
        println!(
            "{name:26} {:5.0} {:5.0} {:5.0} {:5.0}",
            values[0], values[1], values[2], values[3]
        );
    }
    println!("\nPeso: tinta por letra respecto a Regular, a 14 px y 125 %");
    let total = |f| ink(PANGRAM, f, 14.0, 1.25).iter().sum::<f32>();
    for (name, font, base) in [
        ("Inter Medium", fonts::UI_MEDIUM, fonts::UI),
        ("Inter SemiBold", fonts::UI_SEMIBOLD, fonts::UI),
        ("JetBrains Mono SemiBold", fonts::MONO_SEMIBOLD, fonts::MONO),
    ] {
        println!(
            "{name:26} +{:.0} %",
            100.0 * (total(font) / total(base) - 1.0)
        );
    }

    println!("\nAlineación número-texto sin compensar (fuentes de antes), de 11 a 24 px:");
    for (name, body) in [("notas", set[0].1), ("código", set[4].1)] {
        let (mut off, mut worst, mut count) = (0, 0, 0);
        for s in [1.0, 1.25, 1.5, 1.75, 2.0f32] {
            for px in 11..=24 {
                let px = px as f32;
                let line = (px * 1.65).round();
                let base = |font, size| {
                    let mut fs = font_system().write().unwrap();
                    let mut b = Buffer::new_empty(Metrics::new(size, line));
                    let a = to_attributes(font);
                    b.set_rich_text(fs.raw(), [("1", a.clone())], &a, Shaping::Advanced, None);
                    b.shape_until_scroll(fs.raw(), false);
                    let y = b.layout_runs().next().unwrap().line_y;
                    (y * s).round() as i32
                };
                let d = (base(body, px) - base(set[4].1, px * 0.88)).abs();
                count += 1;
                off += i32::from(d > 0);
                worst = worst.max(d);
            }
        }
        println!("{name:8} desalineadas {off} de {count} combinaciones, hasta {worst} px");
    }

    println!("\nCobertura (glifo que falta = cuadro vacío):");
    let groups = [
        ("Español", "áéíóúüñÁÉÍÓÚÜÑ¿¡ªº«»—…·€"),
        ("Puntuación", "“”‘’–•†‰™©®°±×÷²³½¼"),
        ("Símbolos", "←↑→↓↔⇒✓✗✔★☆■□●○◆▲▼∞≈≠≤≥√∑∂π"),
        ("Cajas", "─│┌┐└┘├┤┬┴┼═║╔╗╚╝█░▒▓"),
        ("Emojis", "😀😂😍👍🙏🎉🔥✅❌⚠️❤️🚀📌📝💡👩‍👩‍👧🇪🇨"),
        ("Otros", "Привет Ελληνικά 日本語 中文 한국어 العربية עברית"),
    ];
    for (font_name, font) in [("Inter", fonts::UI), ("JetBrains Mono", fonts::MONO)] {
        for (name, content) in groups {
            let buffer = shape(content, font, 14.0);
            let mut own = 0;
            let mut total = 0;
            let mut missing = String::new();
            let mut others = std::collections::BTreeSet::new();
            for run in buffer.layout_runs() {
                for g in run
                    .glyphs
                    .iter()
                    .filter(|g| run.text[g.start..g.end].trim() != "")
                {
                    total += 1;
                    let fs = font_system().write();
                    let family = fs.unwrap().raw().db().face(g.font_id).unwrap().families[0]
                        .0
                        .clone();
                    if g.glyph_id == 0 {
                        missing.push_str(&run.text[g.start..g.end]);
                    } else if family == font_name {
                        own += 1;
                    } else {
                        others.insert(family);
                    }
                }
            }
            println!("{font_name:15} {name:11} propios {own:2}/{total:2}  del sistema: {others:?}  faltan: {missing:?}");
        }
    }
}

struct Lab {
    doc: Document,
    palette: theme::Palette,
    factor: f32,
}

#[derive(Debug, Clone)]
enum Message {
    Edit(Action),
    Scale(f32),
    Ignore,
}

const NOTE: &str = "# Reunión del martes\n¿Qué falta? ¡Añadir la señal de «guardado» y el pingüino! — 25 °C, 3 × 4 = 12 €\nTexto normal con **negrita** y `código`; flechas → ← ✓ y emojis 👍 🎉 ❤️ 🚀\n\n- [enlace](https://ejemplo.ec) con ilegibles: Il1| O0 rn m\n> Una cita en gris\n日本語 usa una fuente del sistema\n";

fn main() -> iced::Result {
    fonts::load();
    if std::env::args().any(|a| a == "--measure") {
        measure();
        return Ok(());
    }
    let var = |name: &str| std::env::var(name).ok();
    let factor = var("LAB_SCALE")
        .and_then(|v| v.parse().ok())
        .unwrap_or(1.0f32);
    let palette = if var("LAB_DARK").is_some() {
        theme::DARK
    } else {
        theme::LIGHT
    };
    let boot = move || {
        let doc = Document::new(NOTE.into(), true, lang::by_id("markdown"), palette);
        let scale = window::latest()
            .and_then(window::scale_factor)
            .map(Message::Scale);
        let focus = iced::advanced::widget::operate(
            iced::advanced::widget::operation::focusable::focus(Id::new("e")),
        );
        (
            Lab {
                doc,
                palette,
                factor,
            },
            Task::batch([scale, focus]),
        )
    };
    iced::application(boot, update, view)
        .default_font(fonts::UI)
        .title("Lume Pad · tipografía")
        .window_size((760.0, 420.0))
        .subscription(|_| {
            window::events().map(|(_, event)| match event {
                window::Event::Rescaled(scale) => Message::Scale(scale),
                _ => Message::Ignore,
            })
        })
        .scale_factor(move |_| factor)
        .style(move |_, _| iced::theme::Style {
            background_color: palette.background,
            text_color: palette.text,
        })
        .run()
}

fn update(lab: &mut Lab, message: Message) {
    match message {
        Message::Edit(action) => drop(lab.doc.perform(action)),
        Message::Scale(scale) => lab.doc.set_scale(scale * lab.factor),
        Message::Ignore => {}
    }
}

fn view(lab: &Lab) -> Element<'_, Message> {
    let p = lab.palette;
    let line = if p.dark {
        iced::color!(0x383934)
    } else {
        iced::color!(0xdbdcd4)
    };
    let pill = iced::color!(0x3ddc84);
    let pill_text = iced::color!(0x0e2a1a);
    let muted = p.comment;
    let small = move |s: &'static str| text(s).size(size::SMALL).color(muted);
    let tab = move |kind: Icon, name: &'static str, active: bool| {
        let color = if active { pill_text } else { p.text };
        let font = if active { fonts::UI_MEDIUM } else { fonts::UI };
        container(
            row![
                icon(kind, 15.0, color),
                text(name).size(size::TAB).font(font).color(color),
                icon(Icon::Close, 13.0, color),
            ]
            .spacing(7)
            .align_y(Alignment::Center),
        )
        .center_y(36)
        .padding([0, 10])
        .style(move |_| container::Style {
            background: active.then_some(pill.into()),
            border: Border {
                color: if active { pill } else { line },
                width: 1.0,
                radius: border::radius(10),
            },
            ..Default::default()
        })
    };
    let head = row![
        icon(Icon::Text, 18.0, p.text),
        column![
            text("reunión.md")
                .size(size::TITLE)
                .font(fonts::UI_SEMIBOLD),
            small(r"C:\Notas\reunión.md"),
        ],
        space::horizontal(),
        icon(Icon::Save, 17.0, p.text),
        icon(Icon::Search, 17.0, p.text),
        icon(Icon::Wrap, 17.0, p.text),
    ]
    .spacing(10)
    .align_y(Alignment::Center)
    .padding([8, 14]);
    let dock = row![
        tab(Icon::Text, "reunión.md", true),
        tab(Icon::Data, "datos.json", false),
        tab(Icon::Code, "main.rs", false),
        button(icon(Icon::New, 16.0, p.text))
            .style(button::text)
            .on_press(Message::Ignore),
        space::horizontal(),
        icon(Icon::Settings, 17.0, p.text),
    ]
    .spacing(6)
    .align_y(Alignment::Center)
    .padding([6, 12]);
    let status = row![
        space::horizontal(),
        small("Ln 2, Col 14"),
        small("UTF-8"),
        small("CRLF"),
        text("Markdown").size(size::SMALL).font(fonts::UI_MEDIUM),
    ]
    .spacing(18)
    .padding([7, 14]);
    column![
        head,
        container(editor(&lab.doc, Id::new("e"), Message::Edit)).height(Fill),
        dock,
        status
    ]
    .into()
}
