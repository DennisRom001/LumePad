//! Lo que se ve, a partir del estado.

use super::{
    find::Go, update::Event, App, Choice, Message, Modal, State, Tab, DOCK_ITEM, DOCK_LIST, EDITOR,
    FIND_INPUT, PALETTE_INPUT, PALETTE_ITEM, PALETTE_LIST,
};
use crate::{
    core::{
        files::{Encoding, Eol},
        lang::{Family, LANGUAGES},
        settings::{Dock, Theme, MAX_FONT, MIN_FONT},
    },
    editor::editor,
    platform::update::{self, VERSION},
    ui::{
        commands::{fold, hint, keys, Command, COMMANDS},
        controls::*,
        fonts::{self, size},
        grid::Grid,
        icons::{icon, Icon},
        theme::Colors,
    },
};
use iced::{
    border,
    widget::{
        button, center, column, container, mouse_area, opaque, pick_list, row,
        scrollable::{Direction, Scrollbar},
        space, stack, text,
        text::Wrapping,
        text_input, Column, Id, Row, Scrollable,
    },
    Alignment, Border, Color, Element, Fill, Length, Padding, Shadow, Shrink,
};
use std::path::Path;

type El<'a> = Element<'a, Message>;

/// Por debajo de este ancho no se muestra la versión en la barra de estado.
const NARROW: f32 = 768.0;
const DOCK_WIDTH: f32 = 192.0;
/// Ancho de los dos botones de las pestañas y su separación.
const DOCK_BUTTONS: f32 = 74.0;
const CARD_RADIUS: f32 = 16.0;

pub struct PaletteItem {
    pub label: String,
    pub hint: Option<String>,
    pub message: Message,
}

fn family_icon(family: Family) -> Icon {
    match family {
        Family::Text => Icon::Text,
        Family::Data => Icon::Data,
        Family::Code => Icon::Code,
        Family::Log => Icon::Log,
    }
}

fn line<'a>(c: &'a Colors, width: impl Into<Length>, height: impl Into<Length>) -> El<'a> {
    container(space())
        .width(width)
        .height(height)
        .style(|_| c.line.into_style())
        .into()
}

trait IntoStyle {
    fn into_style(self) -> container::Style;
}

impl IntoStyle for Color {
    fn into_style(self) -> container::Style {
        filled(self, 0.0)
    }
}

impl App {
    pub fn style(&self, _: &iced::Theme) -> iced::theme::Style {
        let c = self.colors();
        iced::theme::Style {
            background_color: c.bg,
            text_color: c.fg,
        }
    }

    pub fn view(&self) -> El<'_> {
        let c = self.colors();
        let (dock, card) = (self.dock(c), self.card(c));
        let work: El = match self.settings.dock {
            Dock::Top => column![dock, card]
                .spacing(16)
                .align_x(Alignment::Center)
                .into(),
            Dock::Bottom => column![card, dock]
                .spacing(16)
                .align_x(Alignment::Center)
                .into(),
            Dock::Left => row![dock, card].spacing(16).into(),
            Dock::Right => row![card, dock].spacing(16).into(),
        };
        let work = stack![
            Grid(c.grid),
            container(work).padding(16).width(Fill).height(Fill)
        ];
        let mut layers = vec![column![work, self.status(c)].into()];
        if let Some(modal) = &self.modal {
            layers.push(self.modal(modal, c));
        }
        if let Some(toast) = self.toast(c) {
            layers.push(toast);
        }
        if self.dragging {
            layers.push(drop_target(c));
        }
        stack(layers).into()
    }

    fn dock<'a>(&'a self, c: &'a Colors) -> El<'a> {
        let vertical = self.settings.dock.is_vertical();
        let tabs = self.tabs.iter().map(|t| self.dock_tab(t, vertical, c));
        let bar = Scrollbar::new().width(4).scroller_width(4).margin(0);
        let buttons = [
            (Icon::New, "Nueva pestaña", Command::New),
            (Icon::Settings, "Ajustes", Command::Settings),
        ]
        .map(|(icon, label, command)| {
            let b = IconButton {
                icon,
                label: hint(label, command),
                fg: c.muted,
                active: false,
            };
            icon_button(b, Some(Message::Command(command)), c)
        });
        let frame = |content: El<'a>| {
            container(content).padding(6).style(|_| container::Style {
                background: Some(c.card.into()),
                border: outline(c.line, 16.0),
                ..container::Style::default()
            })
        };
        let [new, settings] = buttons;
        if vertical {
            let list = Scrollable::with_direction(
                Column::with_children(tabs).spacing(6),
                Direction::Vertical(bar),
            )
            .id(DOCK_LIST)
            .style(thin_scroll(c))
            .height(Fill);
            let buttons = row![new, space::horizontal(), settings];
            let content = column![list, line(c, Fill, 1), buttons].spacing(6);
            return frame(content.into()).width(DOCK_WIDTH).height(Fill).into();
        }
        let list = Scrollable::with_direction(
            Row::with_children(tabs).spacing(6),
            Direction::Horizontal(bar),
        )
        .id(DOCK_LIST)
        .style(thin_scroll(c));
        // Los botones van encima, en un hueco reservado: así las pestañas que no caben
        // se desplazan en lugar de empujarlos fuera.
        let room = Padding::ZERO.right(DOCK_BUTTONS);
        let buttons = container(row![new, settings].spacing(2))
            .align_right(Fill)
            .center_y(Fill);
        frame(stack![container(list).padding(room), buttons].into()).into()
    }

    fn dock_tab<'a>(&'a self, tab: &'a Tab, vertical: bool, c: &'a Colors) -> El<'a> {
        let active = tab.id == self.active;
        let hovered = self.hovered.as_ref() == Some(&tab.id);
        let fg = if active { c.pill_fg } else { c.fg };
        let font = if active { fonts::UI_MEDIUM } else { fonts::UI };
        let mark: El = if active {
            icon(family_icon(tab.lang.family), 16.0, fg).into()
        } else {
            let ring = match c.dark {
                true => Color::WHITE.scale_alpha(0.25),
                false => Color::BLACK.scale_alpha(0.15),
            };
            container(space())
                .width(10)
                .height(10)
                .style(move |_| container::Style {
                    background: Some(c.head(tab.lang.family).0.into()),
                    border: outline(ring, 5.0),
                    ..container::Style::default()
                })
                .into()
        };
        let room = if vertical { 112.0 } else { 150.0 };
        let title = text(fonts::fit(&tab.title, font, size::TAB, room))
            .size(size::TAB)
            .font(font)
            .wrapping(Wrapping::None);
        let label = row![mark, title].spacing(8).align_y(Alignment::Center);
        let label = container(label)
            .center_y(Fill)
            .padding(Padding::ZERO.left(10).right(4));

        let dirty = tab.is_dirty();
        let sign: El = if dirty && !hovered {
            container(space())
                .width(8)
                .height(8)
                .style(move |_| filled(fg, 4.0))
                .into()
        } else {
            // Oculto pero con su sitio: la pestaña no cambia de ancho.
            let alpha = if active || hovered { 1.0 } else { 0.0 };
            icon(Icon::Close, 14.0, fg.scale_alpha(alpha)).into()
        };
        let close = button(container(sign).center(24))
            .padding(0)
            .on_press(Message::CloseTab(tab.id.clone()))
            .style(ghost(fg, false, 6.0));

        let width = if vertical { Fill } else { Shrink };
        let inner = row![label.width(width), close].align_y(Alignment::Center);
        let face = button(inner)
            .height(36)
            .width(width)
            .padding(Padding::ZERO.right(5))
            .on_press(Message::Activate(tab.id.clone()))
            .style(move |_, _| button::Style {
                background: match (active, hovered) {
                    (true, _) => Some(c.pill.into()),
                    (_, true) => Some(c.surface.into()),
                    _ => None,
                },
                text_color: fg,
                border: outline(if active { c.pill } else { c.line }, 10.0),
                ..button::Style::default()
            });
        let area = mouse_area(face)
            .on_enter(Message::Hover(tab.id.clone(), true))
            .on_exit(Message::Hover(tab.id.clone(), false))
            .on_middle_press(Message::CloseTab(tab.id.clone()));
        match active {
            true => container(area).id(DOCK_ITEM).into(),
            false => container(area).into(),
        }
    }

    fn card<'a>(&'a self, c: &'a Colors) -> El<'a> {
        let tab = self.tab();
        let (head, fg) = c.head(tab.lang.family);
        let place = match &tab.path {
            Some(path) => Path::new(path)
                .parent()
                .map(|p| p.to_string_lossy().into_owned())
                .unwrap_or_default(),
            None => "Borrador guardado en este equipo".into(),
        };
        let names = column![
            text(&tab.title)
                .size(size::TITLE)
                .font(fonts::UI_SEMIBOLD)
                .wrapping(Wrapping::None),
            text(format!("{} · {place}", tab.lang.label))
                .size(size::SMALL)
                .wrapping(Wrapping::None),
        ]
        .spacing(1);
        let action = |icon, label: &str, command, active, enabled: bool| {
            let b = IconButton {
                icon,
                label: hint(label, command),
                fg,
                active,
            };
            icon_button(b, enabled.then_some(Message::Command(command)), c)
        };
        let wraps = tab.wraps(&self.settings);
        let mut bar = row![
            icon(family_icon(tab.lang.family), 20.0, fg),
            space().width(8),
            container(names).width(Fill).clip(true),
        ];
        if tab.lang.id == "json" {
            bar = bar.push(action(
                Icon::Data,
                "Formatear JSON",
                Command::FormatJson,
                false,
                true,
            ));
        }
        bar = bar
            .push(action(
                Icon::Wrap,
                "Ajuste de línea",
                Command::Wrap,
                wraps,
                true,
            ))
            .push(action(
                Icon::Save,
                "Guardar",
                Command::Save,
                false,
                tab.is_dirty(),
            ));
        let bar = container(bar.spacing(4).align_y(Alignment::Center))
            .center_y(56)
            .padding(Padding::ZERO.left(16).right(10))
            .style(move |_| container::Style {
                text_color: Some(fg),
                background: Some(head.into()),
                border: Border::default().rounded(border::top(CARD_RADIUS - 1.0)),
                ..container::Style::default()
            });

        let body: El = match &tab.state {
            State::Ready(doc) => {
                let editor = editor(doc, EDITOR, Message::Edit);
                match &self.find {
                    Some(find) => stack![editor, self.find_bar(find.replace, c)].into(),
                    None => editor.into(),
                }
            }
            State::Idle | State::Loading => {
                container(text("Abriendo…").size(size::BODY).color(c.muted))
                    .padding(24)
                    .into()
            }
            State::Failed(error) => {
                let again = button(beside(Icon::Reload, "Reintentar", c.pill_fg))
                    .padding([7, 14])
                    .on_press(Message::Retry(tab.id.clone()))
                    .style(|_, _| button::Style {
                        background: Some(c.pill.into()),
                        border: border::rounded(8),
                        ..button::Style::default()
                    });
                let id = tab.id.clone();
                let close = labeled(
                    "Cerrar pestaña",
                    Kind::Plain,
                    false,
                    Message::CloseTab(id),
                    c,
                );
                center(
                    column![
                        text(format!("No se pudo abrir {}", tab.title)).font(fonts::UI_MEDIUM),
                        text(error).size(size::BODY).color(c.muted),
                        row![again, close].spacing(8).align_y(Alignment::Center),
                    ]
                    .spacing(8)
                    .align_x(Alignment::Center),
                )
                .padding(24)
                .into()
            }
        };
        container(column![bar, container(body).height(Fill).width(Fill)])
            .padding(1)
            .width(Fill)
            .height(Fill)
            .style(|_| container::Style {
                background: Some(c.card.into()),
                border: outline(c.line, CARD_RADIUS),
                ..container::Style::default()
            })
            .into()
    }

    fn status<'a>(&'a self, c: &'a Colors) -> El<'a> {
        let tab = self.tab();
        let label = |s: String, color| {
            text(s)
                .size(size::SMALL)
                .color(color)
                .wrapping(Wrapping::None)
        };
        let still = |s: String, color| -> El<'a> {
            container(label(s, color))
                .center_y(Fill)
                .padding([0, 12])
                .into()
        };
        let action = |s: String, about: &str, command| {
            let face = button(container(label(s, c.fg)).center_y(Fill))
                .height(Fill)
                .padding([0, 12])
                .on_press(Message::Command(command))
                .style(ghost(c.fg, false, 0.0));
            hinted(face, hint(about, command), c)
        };

        let mut position = String::from("Ln 1, Col 1");
        if let Some(doc) = tab.doc() {
            let (row, column) = doc.buffer().position();
            position = format!("Ln {row}, Col {column}");
            let selected = doc.buffer().selection().range().len();
            if selected > 0 {
                position += &format!(" ({selected} sel.)");
            }
        }
        let encoding = match tab.encoding {
            Encoding::Utf8 => "UTF-8",
            Encoding::Utf8Bom => "UTF-8 BOM",
            Encoding::Utf16Le => "UTF-16 LE",
            Encoding::Utf16Be => "UTF-16 BE",
            Encoding::Windows1252 => "Windows-1252",
        };
        let eol = match tab.eol {
            Eol::Lf => "LF",
            Eol::Crlf => "CRLF",
        };
        let languages: Vec<_> = LANGUAGES.iter().collect();
        let language = pick_list(languages, Some(tab.lang), Message::Language)
            .text_size(size::SMALL)
            .font(fonts::UI_MEDIUM)
            .padding([7, 12])
            .handle(pick_list::Handle::None)
            .style(|_, status| pick_list::Style {
                // Al cambiar su texto, iced solo repinta la mitad inferior: se pone encima.
                text_color: Color::TRANSPARENT,
                placeholder_color: c.muted,
                handle_color: c.muted,
                background: match status {
                    pick_list::Status::Active => Color::TRANSPARENT.into(),
                    _ => c.fg.scale_alpha(0.1).into(),
                },
                border: Border::default(),
            })
            .menu_style(|_| iced::overlay::menu::Style {
                background: c.card.into(),
                border: outline(c.line, 8.0),
                text_color: c.fg,
                selected_text_color: c.pill_fg,
                selected_background: c.pill.into(),
                shadow: Shadow::default(),
            });
        let wraps = if tab.wraps(&self.settings) {
            "Sí"
        } else {
            "No"
        };

        let mut items = vec![
            still(position, c.fg),
            still(encoding.into(), c.fg),
            action(eol.into(), "Cambiar fin de línea", Command::Eol),
        ];
        if tab.lang.id == "json" {
            items.push(action(
                "Formatear".into(),
                "Formatear JSON",
                Command::FormatJson,
            ));
        }
        let name = label(tab.lang.to_string(), c.fg).font(fonts::UI_MEDIUM);
        let name = container(name).center_y(Fill).padding([0, 12]);
        items.push(stack![language, name].into());
        items.push(action(
            format!("Ajuste de línea: {wraps}"),
            "Alternar ajuste de línea",
            Command::Wrap,
        ));
        if let Some(found) = &self.updates.found {
            let label = text(format!("Actualizar a v{}", found.version))
                .size(size::SMALL)
                .font(fonts::UI_MEDIUM)
                .color(c.accent_ink);
            let face = button(container(label).center_y(Fill))
                .height(Fill)
                .padding([0, 12])
                .on_press(Message::Command(Command::Settings))
                .style(ghost(c.fg, false, 0.0));
            items.push(hinted(face, "Ver la actualización en Ajustes".into(), c));
        }
        if self.size.width >= NARROW {
            items.push(still(format!("Lume Pad v{VERSION}"), c.muted));
        }
        let mut bar = Row::new().align_y(Alignment::Center);
        for (i, item) in items.into_iter().enumerate() {
            if i > 0 {
                bar = bar.push(line(c, 1, Fill));
            }
            bar = bar.push(item);
        }
        let bar = container(bar).align_right(Fill).height(32).clip(true);
        column![line(c, Fill, 1), bar.style(|_| c.bar.into_style())].into()
    }

    fn find_bar<'a>(&'a self, replace: bool, c: &'a Colors) -> El<'a> {
        let (status, failed) = self.find_status();
        let tool = |icon, label: &str, active, message| {
            let b = IconButton {
                icon,
                label: label.into(),
                fg: c.fg,
                active,
            };
            icon_button(b, Some(message), c)
        };
        let search = field(FIND_INPUT, "Buscar…", &self.query.search, failed, c)
            .on_input(Message::FindText)
            .on_submit(Message::FindSubmit);
        let color = if failed { c.danger } else { c.muted };
        let status = text(status)
            .size(11.5)
            .color(color)
            .wrapping(Wrapping::None);
        let mut fields = column![search];
        let mut tools = column![row![
            tool(
                Icon::ArrowUp,
                "Anterior (Shift+Enter)",
                false,
                Message::FindGo(Go::Previous)
            ),
            tool(
                Icon::ArrowDown,
                "Siguiente (Enter)",
                false,
                Message::FindGo(Go::Next)
            ),
            tool(
                Icon::CaseSensitive,
                "Distinguir mayúsculas",
                self.query.case_sensitive,
                Message::FindCase
            ),
            tool(
                Icon::Regex,
                "Expresión regular",
                self.query.regexp,
                Message::FindRegex
            ),
            tool(Icon::Close, "Cerrar (Esc)", false, Message::FindClose),
        ]];
        if replace {
            let with = field(
                Id::new("reemplazar"),
                "Reemplazar…",
                &self.query.replace,
                false,
                c,
            )
            .on_input(Message::ReplaceText)
            .on_submit(Message::Replace);
            fields = fields.push(with);
            tools = tools.push(row![
                tool(Icon::Replace, "Reemplazar (Enter)", false, Message::Replace),
                tool(
                    Icon::ReplaceAll,
                    "Reemplazar todo",
                    false,
                    Message::ReplaceAll
                ),
            ]);
        }
        let fields = fields
            .push(container(status).height(16).padding([0, 4]))
            .spacing(6)
            .width(208);
        let (arrow, label) = match replace {
            true => (Icon::ArrowDown, "Ocultar reemplazar"),
            false => (Icon::ChevronRight, "Mostrar reemplazar"),
        };
        let toggle = tool(arrow, label, false, Message::FindToggleReplace);
        let bar = container(row![toggle, fields, tools.spacing(6)].spacing(4))
            .padding(6)
            .style(|_| floating(c, 12.0));
        container(opaque(bar))
            .align_right(Fill)
            .padding(Padding::new(12.0).right(18))
            .into()
    }

    fn modal<'a>(&'a self, modal: &'a Modal, c: &'a Colors) -> El<'a> {
        let (content, top) = match modal {
            Modal::Palette { text, index } => (self.palette(text, *index, c), true),
            Modal::Settings => (self.settings_panel(c), false),
            Modal::Choice(choice) => (choice_dialog(choice, c), false),
        };
        let dialog = opaque(container(content).style(|_| floating(c, CARD_RADIUS)));
        let place = container(dialog).center_x(Fill).padding(16);
        let place = match top {
            true => place
                .height(Fill)
                .padding(Padding::new(16.0).top(self.size.height * 0.12)),
            false => place.center_y(Fill),
        };
        let shade = Color::from_rgba8(22, 23, 21, 0.32);
        opaque(mouse_area(place.style(move |_| shade.into_style())).on_press(Message::CloseModal))
    }

    /// Comandos y pestañas que contienen todas las palabras buscadas.
    pub fn palette_items(&self) -> Vec<PaletteItem> {
        let Some(Modal::Palette { text, .. }) = &self.modal else {
            return Vec::new();
        };
        let words = fold(text);
        let commands = COMMANDS
            .iter()
            .filter(|e| e.command != Command::Palette)
            .map(|e| PaletteItem {
                label: e.label.into(),
                hint: keys(e.command),
                message: Message::Command(e.command),
            });
        let tabs = self.tabs.iter().map(|t| PaletteItem {
            label: t.title.clone(),
            hint: Some("Ir a pestaña".into()),
            message: Message::Activate(t.id.clone()),
        });
        commands
            .chain(tabs)
            .filter(|item| {
                let label = fold(&item.label);
                words.split_whitespace().all(|w| label.contains(w))
            })
            .collect()
    }

    fn palette<'a>(&'a self, value: &'a str, index: usize, c: &'a Colors) -> El<'a> {
        let input = text_input("Buscar comando o pestaña…", value)
            .id(PALETTE_INPUT)
            .size(15)
            .padding([14, 0])
            .on_input(Message::PaletteText)
            .on_submit(Message::PaletteSubmit)
            .style(|_, _| plain_input(c));
        let search = row![icon(Icon::Search, 17.0, c.muted), input]
            .spacing(10)
            .align_y(Alignment::Center);
        let items = self.palette_items();
        let list: El = if items.is_empty() {
            container(
                text("Ningún comando coincide.")
                    .size(size::BODY)
                    .color(c.muted),
            )
            .padding(16)
            .into()
        } else {
            let rows = items.into_iter().enumerate().map(|(i, item)| {
                let on = i == index;
                let label = fonts::fit(&item.label, fonts::UI, size::TAB, 360.0);
                let mut content = row![
                    text(label).size(size::TAB).wrapping(Wrapping::None),
                    space::horizontal()
                ];
                if let Some(hint) = item.hint {
                    let color = if on { c.pill_fg } else { c.muted };
                    content = content.push(text(hint).size(size::SMALL).color(color));
                }
                let face = button(content.align_y(Alignment::Center))
                    .width(Fill)
                    .padding([8, 12])
                    .on_press(Message::PaletteRun(i))
                    .style(move |_, _| button::Style {
                        background: on.then_some(c.pill.into()),
                        text_color: if on { c.pill_fg } else { c.fg },
                        border: border::rounded(8),
                        ..button::Style::default()
                    });
                let area = mouse_area(face).on_enter(Message::PaletteHover(i));
                let row = container(area);
                if on { row.id(PALETTE_ITEM) } else { row }.into()
            });
            let bar = Scrollbar::new().width(4).scroller_width(4);
            let list =
                Scrollable::with_direction(Column::with_children(rows), Direction::Vertical(bar))
                    .id(PALETTE_LIST)
                    .style(thin_scroll(c));
            container(list)
                .padding(6)
                .max_height(self.size.height * 0.46)
                .into()
        };
        column![container(search).padding([0, 16]), line(c, Fill, 1), list]
            .width(Length::Fixed(540.0_f32.min(self.size.width - 32.0)))
            .into()
    }

    fn settings_panel<'a>(&'a self, c: &'a Colors) -> El<'a> {
        let s = &self.settings;
        let entry = |label: &'a str, about: &'a str, control: El<'a>| -> El<'a> {
            let mut names = column![text(label).size(14)];
            if !about.is_empty() {
                names = names.push(text(about).size(size::SMALL).color(c.muted));
            }
            container(
                row![names, space::horizontal(), control]
                    .spacing(12)
                    .align_y(Alignment::Center),
            )
            .padding([11, 0])
            .into()
        };
        let theme = segmented(
            s.theme,
            &[
                (Theme::System, "Sistema"),
                (Theme::Light, "Claro"),
                (Theme::Dark, "Oscuro"),
            ],
            |t| Message::Adjust(Command::Theme(t)),
            c,
        );
        let dock = segmented(
            s.dock,
            &[
                (Dock::Top, "Arriba"),
                (Dock::Bottom, "Abajo"),
                (Dock::Left, "Izquierda"),
                (Dock::Right, "Derecha"),
            ],
            |d| Message::Adjust(Command::Dock(d)),
            c,
        );
        let step = |icon, label: &str, command, enabled: bool| {
            let b = IconButton {
                icon,
                label: hint(label, command),
                fg: c.fg,
                active: false,
            };
            icon_button(b, enabled.then_some(Message::Adjust(command)), c)
        };
        let zoom = row![
            step(
                Icon::Minus,
                "Reducir",
                Command::ZoomOut,
                s.font_size > MIN_FONT
            ),
            container(text(format!("{} px", s.font_size)).size(size::BODY)).center_x(48),
            step(
                Icon::New,
                "Aumentar",
                Command::ZoomIn,
                s.font_size < MAX_FONT
            ),
        ]
        .align_y(Alignment::Center);
        let toggle = |on, command| switch(on, Message::Adjust(command), c);
        let mut rows = vec![
            entry("Tema", "", theme),
            entry("Pestañas", "", dock),
            entry("Tamaño del texto", "", zoom.into()),
            entry(
                "Números de línea en textos",
                "En código siempre se muestran",
                toggle(s.text_line_numbers, Command::Numbers),
            ),
            entry(
                "Ajustar líneas en textos",
                ".txt y .md",
                toggle(s.wrap_text, Command::WrapText),
            ),
            entry(
                "Ajustar líneas en código y datos",
                "",
                toggle(s.wrap_code, Command::WrapCode),
            ),
        ];
        rows.extend(self.update_rows(c));
        let mut list = Column::new();
        for (i, item) in rows.into_iter().enumerate() {
            if i > 0 {
                list = list.push(line(c, Fill, 1));
            }
            list = list.push(item);
        }
        let close = IconButton {
            icon: Icon::Close,
            label: "Cerrar (Esc)".into(),
            fg: c.fg,
            active: false,
        };
        let head = row![
            text("Ajustes").size(16).font(fonts::UI_SEMIBOLD),
            space::horizontal(),
            icon_button(close, Some(Message::CloseModal), c),
        ]
        .align_y(Alignment::Center);
        let bar = Scrollbar::new().width(4).scroller_width(4);
        let list = Scrollable::with_direction(
            container(list).padding(Padding::new(20.0).top(0).bottom(10)),
            Direction::Vertical(bar),
        )
        .style(thin_scroll(c));
        column![
            container(head).padding(Padding::new(12.0).left(20).bottom(2)),
            list
        ]
        .width(Length::Fixed(520.0_f32.min(self.size.width - 32.0)))
        .into()
    }

    fn update_rows<'a>(&'a self, c: &'a Colors) -> Vec<El<'a>> {
        let version = column![
            text("Lume Pad").size(14),
            text(format!("Versión {VERSION}"))
                .size(size::SMALL)
                .color(c.muted),
        ];
        if !update::supported() {
            let about = "Esta copia no se actualiza sola: descarga las versiones nuevas de GitHub.";
            let about = text(about).size(size::SMALL).color(c.muted);
            let content = column![version, about].spacing(6);
            return vec![container(content).padding([11, 0]).into()];
        }
        let (label, kind, event) = match self.updates.found {
            Some(_) => ("Instalar y reiniciar", Kind::Primary, Event::Install),
            None => (
                "Buscar actualizaciones",
                Kind::Neutral,
                Event::Check { silent: false },
            ),
        };
        let action = (!self.updates.busy()).then_some(Message::Update(event));
        let head = row![
            version,
            space::horizontal(),
            labeled_maybe(label, kind, action, c)
        ]
        .align_y(Alignment::Center);
        let mut content = column![head].spacing(4);
        let (status, failed) = self.update_status();
        if !status.is_empty() {
            let color = if failed { c.danger } else { c.muted };
            content = content.push(text(status).size(size::SMALL).color(color));
        }
        let about = column![
            text("Buscar actualizaciones al abrir").size(14),
            text("Consulta GitHub una vez en cada inicio")
                .size(size::SMALL)
                .color(c.muted),
        ];
        let toggle = switch(
            self.settings.check_updates,
            Message::Adjust(Command::UpdatesOnStartup),
            c,
        );
        let startup = row![about, space::horizontal(), toggle].align_y(Alignment::Center);
        vec![
            container(content).padding([11, 0]).into(),
            container(startup).padding([11, 0]).into(),
        ]
    }

    fn toast<'a>(&'a self, c: &'a Colors) -> Option<El<'a>> {
        let toast = self.toast.as_ref()?;
        let color = if toast.error { c.danger } else { c.fg };
        let close = IconButton {
            icon: Icon::Close,
            label: "Descartar aviso".into(),
            fg: c.muted,
            active: false,
        };
        let body = row![
            container(text(&toast.text).size(size::BODY).color(color)).max_width(520),
            icon_button(close, Some(Message::CloseToast), c),
        ]
        .spacing(8)
        .align_y(Alignment::Center);
        let body = container(body)
            .padding(Padding::new(6.0).left(16))
            .style(|_| floating(c, 12.0));
        Some(
            container(opaque(body))
                .center_x(Fill)
                .align_bottom(Fill)
                .padding(Padding::new(16.0).bottom(48))
                .into(),
        )
    }
}

fn choice_dialog<'a>(choice: &'a Choice, c: &'a Colors) -> El<'a> {
    let last = choice.actions.len();
    let cancel = labeled(
        "Cancelar",
        Kind::Plain,
        choice.selected == last,
        Message::CloseModal,
        c,
    );
    // La principal queda a la derecha.
    let answers = choice.actions.iter().enumerate().rev().map(|(i, a)| {
        let kind = if a.danger {
            Kind::Danger
        } else {
            Kind::Primary
        };
        labeled(&a.label, kind, choice.selected == i, a.message.clone(), c)
    });
    let buttons = Row::new().push(cancel).extend(answers).spacing(4);
    column![
        text(&choice.title).size(16).font(fonts::UI_SEMIBOLD),
        text(&choice.body).size(size::TAB).color(c.muted),
        container(buttons)
            .align_right(Fill)
            .padding(Padding::ZERO.top(12)),
    ]
    .spacing(6)
    .padding(20)
    .width(430)
    .into()
}

fn drop_target(c: &Colors) -> El<'_> {
    let label = column![
        icon(Icon::Download, 30.0, c.accent_ink),
        text("Suelta para abrir")
            .size(15)
            .font(fonts::UI_MEDIUM)
            .color(c.accent_ink),
    ]
    .spacing(8)
    .align_x(Alignment::Center);
    let area = center(label).style(|_| container::Style {
        background: Some(c.bg.scale_alpha(0.9).into()),
        border: Border {
            width: 2.0,
            ..outline(c.accent, CARD_RADIUS)
        },
        ..container::Style::default()
    });
    container(area).padding(12).into()
}
