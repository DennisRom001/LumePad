//! Botones, interruptores y demás piezas que se repiten.

use super::{
    fonts::{self, size},
    icons::{icon, Icon},
    theme::Colors,
};
use iced::{
    border,
    widget::{button, container, row, text, text_input, tooltip, Id},
    Alignment, Border, Color, Element, Shadow, Vector,
};
use std::time::Duration;

const TOOLTIP_DELAY: Duration = Duration::from_millis(500);

/// Botón sin fondo que se tiñe con el color del texto al pasar por encima.
pub fn ghost(
    fg: Color,
    active: bool,
    radius: f32,
) -> impl Fn(&iced::Theme, button::Status) -> button::Style {
    move |_, status| {
        let alpha = match status {
            button::Status::Hovered | button::Status::Pressed => 0.12,
            _ if active => 0.12,
            _ => 0.0,
        };
        button::Style {
            background: (alpha > 0.0).then(|| fg.scale_alpha(alpha).into()),
            text_color: fg,
            border: border::rounded(radius),
            ..button::Style::default()
        }
    }
}

pub fn hinted<'a, M: 'a>(
    content: impl Into<Element<'a, M>>,
    label: String,
    c: &'a Colors,
) -> Element<'a, M> {
    let label = text(label).size(size::SMALL).color(c.fg);
    tooltip(
        content,
        container(label).padding([5, 9]),
        tooltip::Position::Bottom,
    )
    .gap(6)
    .delay(TOOLTIP_DELAY)
    .style(|_| container::Style {
        background: Some(c.surface.into()),
        border: outline(c.line, 8.0),
        ..container::Style::default()
    })
    .into()
}

pub struct IconButton {
    pub icon: Icon,
    pub label: String,
    pub fg: Color,
    pub active: bool,
}

/// Botón cuadrado de 32 px. Sin mensaje queda desactivado.
pub fn icon_button<'a, M: Clone + 'a>(
    b: IconButton,
    on_press: Option<M>,
    c: &'a Colors,
) -> Element<'a, M> {
    let fg = match on_press {
        Some(_) => b.fg,
        None => b.fg.scale_alpha(0.4),
    };
    let face = container(icon(b.icon, 17.0, fg)).center(32);
    let button = button(face)
        .padding(0)
        .on_press_maybe(on_press)
        .style(ghost(b.fg, b.active, 8.0));
    hinted(button, b.label, c)
}

/// Pista de 44×24 con 2 px de relleno: quedan 40 px útiles y el círculo de 20 px
/// se apoya en un extremo u otro, así que nunca toca el borde.
pub fn switch<'a, M: Clone + 'a>(on: bool, message: M, c: &'a Colors) -> Element<'a, M> {
    let knob = container("")
        .width(20)
        .height(20)
        .style(|_| container::Style {
            background: Some(Color::WHITE.into()),
            border: border::rounded(10),
            ..container::Style::default()
        });
    let track = container(knob).width(40).height(20);
    let track = match on {
        true => track.align_right(40),
        false => track.align_left(40),
    };
    button(track)
        .width(44)
        .height(24)
        .padding(2)
        .clip(true)
        .on_press(message)
        .style(move |_, _| button::Style {
            background: Some(if on { c.accent } else { c.switch_off }.into()),
            border: border::rounded(12),
            ..button::Style::default()
        })
        .into()
}

pub fn segmented<'a, T: Copy + PartialEq + 'a, M: Clone + 'a>(
    value: T,
    options: &[(T, &'a str)],
    message: impl Fn(T) -> M,
    c: &'a Colors,
) -> Element<'a, M> {
    let items = options.iter().map(|(option, label)| {
        let on = *option == value;
        let font = if on { fonts::UI_MEDIUM } else { fonts::UI };
        button(text(*label).size(size::BODY).font(font))
            .padding([6, 12])
            .on_press(message(*option))
            .style(move |_, status| {
                let hovered = status == button::Status::Hovered;
                button::Style {
                    background: on.then(|| if c.dark { c.line } else { c.surface }.into()),
                    text_color: if on || hovered { c.fg } else { c.muted },
                    border: outline(if on { c.line } else { Color::TRANSPARENT }, 8.0),
                    ..button::Style::default()
                }
            })
            .into()
    });
    container(row(items))
        .padding(4)
        .style(|_| filled(c.surface_2, 12.0))
        .into()
}

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Primary,
    Danger,
    Neutral,
    Plain,
}

/// Botón con texto. `selected` dibuja el contorno de la opción que activaría Intro.
pub fn labeled<'a, M: Clone + 'a>(
    label: &'a str,
    kind: Kind,
    selected: bool,
    message: M,
    c: &'a Colors,
) -> Element<'a, M> {
    let face = labeled_maybe(label, kind, Some(message), c);
    container(face)
        .padding(3)
        .style(move |_| container::Style {
            border: Border {
                width: 2.0,
                ..outline(
                    if selected {
                        c.accent
                    } else {
                        Color::TRANSPARENT
                    },
                    11.0,
                )
            },
            ..container::Style::default()
        })
        .into()
}

/// El botón solo, sin anillo de foco. Sin mensaje queda atenuado y no responde.
pub fn labeled_maybe<'a, M: Clone + 'a>(
    label: &'a str,
    kind: Kind,
    message: Option<M>,
    c: &'a Colors,
) -> Element<'a, M> {
    let alpha = if message.is_some() { 1.0 } else { 0.5 };
    let font = match kind {
        Kind::Plain => fonts::UI,
        _ => fonts::UI_MEDIUM,
    };
    let face = button(text(label).size(size::TAB).font(font))
        .padding([7, 14])
        .on_press_maybe(message)
        .style(move |_, status| {
            let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
            let (background, fg, line) = match kind {
                Kind::Primary => (Some(c.pill), c.pill_fg, c.pill),
                Kind::Danger => (hovered.then_some(c.surface_2), c.danger, c.line),
                Kind::Neutral => {
                    let color = if hovered { c.line } else { c.surface_2 };
                    (Some(color), c.fg, Color::TRANSPARENT)
                }
                Kind::Plain => (hovered.then_some(c.surface_2), c.fg, Color::TRANSPARENT),
            };
            button::Style {
                background: background.map(|b| b.scale_alpha(alpha).into()),
                text_color: fg.scale_alpha(alpha),
                border: outline(line.scale_alpha(alpha), 8.0),
                ..button::Style::default()
            }
        });
    face.into()
}

pub fn field<'a, M: Clone + 'a>(
    id: Id,
    placeholder: &str,
    value: &str,
    failed: bool,
    c: &'a Colors,
) -> text_input::TextInput<'a, M> {
    text_input(placeholder, value)
        .id(id)
        .size(size::BODY)
        .padding([7, 10])
        .style(move |_, status| {
            let line = match status {
                _ if failed => c.danger,
                text_input::Status::Focused { .. } => c.accent,
                _ => c.line,
            };
            text_input::Style {
                background: c.surface.into(),
                border: outline(line, 8.0),
                ..plain_input(c)
            }
        })
}

pub fn plain_input(c: &Colors) -> text_input::Style {
    text_input::Style {
        background: Color::TRANSPARENT.into(),
        border: Border::default(),
        icon: c.muted,
        placeholder: c.muted,
        value: c.fg,
        selection: c.selection,
    }
}

pub fn outline(color: Color, radius: f32) -> Border {
    Border {
        color,
        width: 1.0,
        radius: border::radius(radius),
    }
}

pub fn filled(color: Color, radius: f32) -> container::Style {
    container::Style {
        background: Some(color.into()),
        border: border::rounded(radius),
        ..container::Style::default()
    }
}

/// Tarjeta que flota sobre lo demás.
pub fn floating(c: &Colors, radius: f32) -> container::Style {
    container::Style {
        background: Some(c.card.into()),
        border: outline(c.line, radius),
        shadow: Shadow {
            color: Color::BLACK.scale_alpha(if c.dark { 0.4 } else { 0.16 }),
            offset: Vector::new(0.0, 6.0),
            blur_radius: 20.0,
        },
        ..container::Style::default()
    }
}

/// Barra de desplazamiento fina, sin fondo.
pub fn thin_scroll(
    c: &Colors,
) -> impl Fn(&iced::Theme, iced::widget::scrollable::Status) -> iced::widget::scrollable::Style {
    let color = c.edge.scale_alpha(0.6);
    move |theme, status| {
        let mut style = iced::widget::scrollable::default(theme, status);
        for rail in [&mut style.vertical_rail, &mut style.horizontal_rail] {
            rail.background = None;
            rail.border = Border::default();
            rail.scroller.background = color.into();
            rail.scroller.border = border::rounded(2);
        }
        style.gap = None;
        style
    }
}

/// Icono y texto en una fila, centrados.
pub fn beside<'a, M: 'a>(kind: Icon, label: &'a str, color: Color) -> Element<'a, M> {
    let label = text(label)
        .size(size::BODY)
        .font(fonts::UI_MEDIUM)
        .color(color);
    row![icon(kind, 14.0, color), label]
        .spacing(6)
        .align_y(Alignment::Center)
        .into()
}
