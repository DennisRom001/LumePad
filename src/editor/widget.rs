//! El editor como componente de iced: dibuja y traduce teclado y ratón en acciones.
//! No pinta el fondo: lo pone la ventana, y repintarlo aquí costaría en cada fotograma.

use super::{view::first_baseline, view::Visible, Action, Dir, Document, Motion};
use crate::ui::commands::shortcut;
use iced::advanced::{
    clipboard,
    graphics::text::{cosmic_text::Buffer, Raw, Renderer as _},
    input_method,
    layout::{self, Layout},
    mouse::{self, click},
    renderer::{self, Quad},
    widget::{operation::Focusable, tree, Id, Operation, Tree, Widget},
    Clipboard, InputMethod, Renderer as _, Shell,
};
use iced::{
    keyboard::{self, key::Named, Key},
    window, Border, Color, Element, Event, Length, Point, Rectangle, Renderer, Size, Theme, Vector,
};
use std::{
    sync::Arc,
    time::{Duration, Instant},
};

const BLINK: Duration = Duration::from_millis(530);
/// Tras este tiempo sin actividad el cursor queda fijo y la app no dibuja nada más.
const BLINK_FOR: Duration = Duration::from_secs(6);
const SCROLLBAR: f32 = 12.0;

pub struct Editor<'a, Message> {
    document: &'a Document,
    id: Id,
    on_action: Box<dyn Fn(Action) -> Message + 'a>,
}

pub fn editor<'a, Message>(
    document: &'a Document,
    id: Id,
    on_action: impl Fn(Action) -> Message + 'a,
) -> Editor<'a, Message> {
    Editor {
        document,
        id,
        on_action: Box::new(on_action),
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Drag {
    Text,
    /// Distancia del ratón al inicio del indicador.
    Bar(f32),
}

struct State {
    focused: bool,
    window_focused: bool,
    active_since: Instant,
    now: Instant,
    seen: (u64, super::history::Selection),
    drag: Option<Drag>,
    click: Option<click::Click>,
    preedit: Option<input_method::Preedit>,
    modifiers: keyboard::Modifiers,
    /// Último indicador dibujado: inicio y tamaño, entre 0 y 1.
    bar: std::cell::Cell<Option<(f32, f32)>>,
    caret: std::cell::Cell<Option<Rectangle>>,
}

impl State {
    fn blinking(&self) -> bool {
        self.focused && self.window_focused && self.now - self.active_since < BLINK_FOR
    }

    fn caret_on(&self) -> bool {
        let phase = (self.now - self.active_since).as_millis() / BLINK.as_millis();
        self.focused && self.window_focused && (!self.blinking() || phase.is_multiple_of(2))
    }

    fn wake(&mut self) {
        self.active_since = Instant::now();
        self.now = self.active_since;
    }
}

impl Focusable for State {
    fn is_focused(&self) -> bool {
        self.focused
    }

    fn focus(&mut self) {
        self.focused = true;
        self.wake();
    }

    fn unfocus(&mut self) {
        self.focused = false;
    }
}

impl<Message> Widget<Message, Theme, Renderer> for Editor<'_, Message> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        let now = Instant::now();
        tree::State::new(State {
            focused: false,
            window_focused: true,
            active_since: now,
            now,
            seen: Default::default(),
            drag: None,
            click: None,
            preedit: None,
            modifiers: Default::default(),
            bar: Default::default(),
            caret: Default::default(),
        })
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }

    fn layout(&mut self, _: &mut Tree, _: &Renderer, limits: &layout::Limits) -> layout::Node {
        let size = limits.max();
        let mut view = self.document.view.borrow_mut();
        if view.size != size {
            view.size = size;
            view.scroll(self.document.buffer.rope(), 0.0, 0.0);
        }
        layout::Node::new(size)
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        _: &Renderer,
        op: &mut dyn Operation,
    ) {
        let state = tree.state.downcast_mut::<State>();
        op.focusable(Some(&self.id), layout.bounds(), state);
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        _: &Theme,
        _: &renderer::Style,
        layout: Layout<'_>,
        _: mouse::Cursor,
        _: &Rectangle,
    ) {
        let state = tree.state.downcast_ref::<State>();
        let bounds = layout.bounds();
        let origin = Vector::new(bounds.x, bounds.y);
        let doc = self.document;
        let rope = doc.buffer.rope();
        let selection = doc.buffer.selection();
        let mut view = doc.view.borrow_mut();
        let palette = view.palette;
        let scale = view.scale;
        let baseline = (view.baseline() * scale).round();
        let snap = |v: f32| (v * scale).round() / scale;
        // iced redondea por separado la posición y la línea base. Aquí se compensa para que
        // el texto y su número acaben exactamente en la misma fila de píxeles.
        let top = |y: f32, text: &Buffer| {
            let base = ((y + bounds.y) * scale).round() + baseline;
            (base - (first_baseline(text) * scale).round() + 0.25) / scale
        };
        let visible = view.visible(rope);
        let gutter = view.gutter(rope);
        let text_x = view.text_x(rope);
        let line = rope.char_to_line(selection.head);
        let caret = view.caret(rope, &visible, selection.head);
        state.caret.set(caret);
        let range = selection.range();
        let on_match = doc
            .matches
            .binary_search_by_key(&range.start, |m| m.start)
            .is_ok_and(|i| doc.matches[i] == range);

        let fill = |r: &mut Renderer, rect: Rectangle, radius: f32, color: Color| {
            // Bordes en píxeles enteros: sin líneas difuminadas.
            let (x, y) = (snap(rect.x + bounds.x), snap(rect.y + bounds.y));
            let rect = Rectangle {
                x,
                y,
                width: snap(rect.x + bounds.x + rect.width) - x,
                height: snap(rect.y + bounds.y + rect.height) - y,
            };
            r.fill_quad(
                Quad {
                    bounds: rect,
                    border: Border::default().rounded(radius),
                    ..Quad::default()
                },
                color,
            );
        };
        // El texto desplazado en horizontal no debe pisar el margen.
        let area = Rectangle {
            x: gutter,
            y: 0.0,
            width: (bounds.width - gutter).max(0.0),
            height: bounds.height,
        };
        renderer.with_layer(area + origin, |r| {
            for v in &visible {
                if v.block.line == line && selection.is_empty() {
                    let row = Rectangle {
                        y: v.y,
                        height: v.height,
                        ..area
                    };
                    fill(r, row, 0.0, palette.line_active);
                }
                let first = doc.matches.partition_point(|m| m.end <= v.chars.start);
                for m in doc.matches[first..]
                    .iter()
                    .take_while(|m| m.start < v.chars.end)
                {
                    let color = match *m == range {
                        true => palette.match_active,
                        false => palette.matches,
                    };
                    for rect in view.cover(rope, v, m) {
                        fill(r, rect, 3.0, color);
                    }
                }
                if !selection.is_empty() && !on_match {
                    for rect in view.cover(rope, v, &range) {
                        fill(r, rect, 0.0, palette.selection);
                    }
                }
                r.fill_raw(raw(
                    &v.text,
                    Point::new(snap(text_x + bounds.x), top(v.y, &v.text)),
                    palette.text,
                    area + origin,
                ));
            }
            if let Some(caret) = caret.filter(|_| state.caret_on()) {
                fill(r, caret, 0.0, palette.text);
            }
        });

        if view.numbers {
            let clip = Rectangle {
                width: gutter,
                ..Rectangle::with_size(bounds.size())
            } + origin;
            renderer.with_layer(clip, |r| {
                for v in visible.iter().filter(|v: &&Visible| v.block.piece == 0) {
                    let text = view.number(v.block.line, v.block.line == line);
                    let width = text.layout_runs().next().map_or(0.0, |run| run.line_w);
                    let color = if v.block.line == line {
                        palette.text
                    } else {
                        palette.gutter
                    };
                    r.fill_raw(raw(
                        &text,
                        Point::new(bounds.x + gutter - 10.0 - width, top(v.y, &text)),
                        color,
                        clip,
                    ));
                }
            });
        }

        let bar = view.scrollbar(rope, &visible);
        state.bar.set(bar);
        if let Some((start, size)) = bar {
            let thumb = Rectangle::new(
                Point::new(bounds.width - 9.0, start * bounds.height + 2.0),
                Size::new(6.0, (size * bounds.height - 4.0).max(8.0)),
            );
            let alpha = if matches!(state.drag, Some(Drag::Bar(_))) {
                0.9
            } else {
                0.5
            };
            renderer.with_layer(bounds, |r| {
                fill(r, thumb, 3.0, palette.scrollbar.scale_alpha(alpha));
            });
        }
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _: &Rectangle,
        _: &Renderer,
    ) -> mouse::Interaction {
        let state = tree.state.downcast_ref::<State>();
        let bounds = layout.bounds();
        match cursor.position_in(bounds) {
            Some(p) if state.bar.get().is_some() && p.x > bounds.width - SCROLLBAR => {
                mouse::Interaction::Idle
            }
            Some(_) => mouse::Interaction::Text,
            None => mouse::Interaction::None,
        }
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        _: &Rectangle,
    ) {
        let state = tree.state.downcast_mut::<State>();
        let bounds = layout.bounds();
        let send = |shell: &mut Shell<'_, Message>, action| {
            shell.publish((self.on_action)(action));
            shell.capture_event();
        };

        match event {
            Event::Window(window::Event::RedrawRequested(now)) => {
                let seen = (
                    self.document.buffer.version(),
                    self.document.buffer.selection(),
                );
                if seen != state.seen {
                    state.seen = seen;
                    state.active_since = *now;
                }
                state.now = (*now).max(state.active_since);
                if state.blinking() {
                    let elapsed = (state.now - state.active_since).as_millis();
                    let next = (elapsed / BLINK.as_millis() + 1) as u32;
                    shell.request_redraw_at(state.active_since + BLINK * next);
                }
                if state.focused {
                    if let Some(caret) = state.caret.get() {
                        shell.request_input_method(&InputMethod::Enabled {
                            cursor: caret + Vector::new(bounds.x, bounds.y),
                            purpose: input_method::Purpose::Normal,
                            preedit: state.preedit.clone(),
                        });
                    }
                }
            }
            Event::Window(window::Event::Focused) => {
                state.window_focused = true;
                state.wake();
                shell.request_redraw();
            }
            Event::Window(window::Event::Unfocused) => {
                state.window_focused = false;
                state.drag = None;
                shell.request_redraw();
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                let Some(point) = cursor.position_in(bounds) else {
                    state.focused = false;
                    return;
                };
                state.focus();
                shell.request_redraw();
                if let Some((start, size)) = state
                    .bar
                    .get()
                    .filter(|_| point.x > bounds.width - SCROLLBAR)
                {
                    let at = point.y / bounds.height;
                    let grab = if (start..start + size).contains(&at) {
                        at - start
                    } else {
                        size / 2.0
                    };
                    state.drag = Some(Drag::Bar(grab));
                    return send(shell, Action::ScrollTo(fraction(at - grab, size)));
                }
                let press = click::Click::new(point, mouse::Button::Left, state.click);
                state.click = Some(press);
                send(
                    shell,
                    match press.kind() {
                        click::Kind::Single => {
                            state.drag = Some(Drag::Text);
                            Action::Press(point, state.modifiers.shift())
                        }
                        click::Kind::Double => Action::SelectWord(point),
                        click::Kind::Triple => Action::SelectLine(point),
                    },
                );
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                if state.drag.take().is_some() {
                    shell.request_redraw();
                }
            }
            Event::Mouse(mouse::Event::CursorMoved { position }) => {
                let point = Point::new(position.x - bounds.x, position.y - bounds.y);
                match state.drag {
                    Some(Drag::Text) => send(shell, Action::Press(point, true)),
                    Some(Drag::Bar(grab)) => {
                        let size = state.bar.get().map_or(0.1, |b| b.1);
                        send(
                            shell,
                            Action::ScrollTo(fraction(point.y / bounds.height - grab, size)),
                        );
                    }
                    None => {}
                }
            }
            Event::Mouse(mouse::Event::WheelScrolled { delta }) if cursor.is_over(bounds) => {
                let (x, y) = match *delta {
                    mouse::ScrollDelta::Lines { x, y } => {
                        let step = self.document.view.borrow().line_height() * 3.0;
                        (x * step, y * step)
                    }
                    mouse::ScrollDelta::Pixels { x, y } => (x, y),
                };
                send(shell, Action::Scroll(-x, -y));
            }
            Event::InputMethod(event) if state.focused => match event {
                input_method::Event::Opened | input_method::Event::Closed => state.preedit = None,
                input_method::Event::Preedit(content, selection) => {
                    state.preedit = (!content.is_empty()).then(|| input_method::Preedit {
                        content: content.clone(),
                        selection: selection.clone(),
                        text_size: None,
                    });
                    shell.request_redraw();
                }
                input_method::Event::Commit(text) => send(shell, Action::Type(text.clone())),
            },
            Event::Keyboard(keyboard::Event::ModifiersChanged(m)) => state.modifiers = *m,
            Event::Keyboard(keyboard::Event::KeyPressed {
                key,
                physical_key,
                modifiers,
                text,
                ..
            }) if state.focused => {
                // En macOS, Alt+Z también escribiría «Ω».
                if shortcut(key, *physical_key, *modifiers).is_some() {
                    return;
                }
                if modifiers.command() && !modifiers.alt() {
                    let latin = key.to_latin(*physical_key).map(|c| c.to_ascii_lowercase());
                    match latin {
                        Some('c') => {
                            clipboard.write(clipboard::Kind::Standard, self.document.copy_text());
                            return shell.capture_event();
                        }
                        Some('x') => {
                            clipboard.write(clipboard::Kind::Standard, self.document.copy_text());
                            return send(shell, Action::Cut);
                        }
                        Some('v') => {
                            if let Some(text) = clipboard.read(clipboard::Kind::Standard) {
                                send(shell, Action::Paste(text));
                            }
                            return;
                        }
                        _ => {}
                    }
                }
                if let Some(action) = binding(key, *physical_key, *modifiers) {
                    return send(shell, action);
                }
                // AltGr llega como Ctrl+Alt en Windows y sí escribe.
                let plain = !modifiers.logo() && modifiers.control() == modifiers.alt();
                let option = cfg!(target_os = "macos") && !modifiers.logo() && !modifiers.control();
                if let Some(text) = text.as_ref().filter(|_| plain || option) {
                    if !text.is_empty() && !text.chars().any(char::is_control) {
                        send(shell, Action::Type(text.to_string()));
                    }
                }
            }
            _ => {}
        }
    }
}

fn fraction(start: f32, size: f32) -> f64 {
    (start / (1.0 - size).max(0.001)) as f64
}

fn raw(text: &Arc<Buffer>, position: Point, color: Color, clip_bounds: Rectangle) -> Raw {
    Raw {
        buffer: Arc::downgrade(text),
        position,
        color,
        clip_bounds,
    }
}

fn binding(
    key: &Key,
    physical: keyboard::key::Physical,
    modifiers: keyboard::Modifiers,
) -> Option<Action> {
    use Dir::{Back, Forward};
    let select = modifiers.shift();
    let command = modifiers.command();
    let word = modifiers.jump();
    let mac_line = modifiers.macos_command();
    let go = |motion| Some(Action::Move(motion, select));
    let side = |dir| match (mac_line, word) {
        (true, _) => Motion::RowEdge(dir),
        (_, true) => Motion::Word(dir),
        _ => Motion::Char(dir),
    };
    if let Key::Named(named) = key {
        return match named {
            Named::ArrowLeft => go(side(Back)),
            Named::ArrowRight => go(side(Forward)),
            Named::ArrowUp if mac_line => go(Motion::Document(Back)),
            Named::ArrowDown if mac_line => go(Motion::Document(Forward)),
            Named::ArrowUp if !modifiers.alt() => go(Motion::Rows(-1)),
            Named::ArrowDown if !modifiers.alt() => go(Motion::Rows(1)),
            Named::PageUp => go(Motion::Page(Back)),
            Named::PageDown => go(Motion::Page(Forward)),
            Named::Home if command => go(Motion::Document(Back)),
            Named::End if command => go(Motion::Document(Forward)),
            Named::Home => go(Motion::RowEdge(Back)),
            Named::End => go(Motion::RowEdge(Forward)),
            Named::Backspace => Some(Action::Delete(Back, word)),
            Named::Delete => Some(Action::Delete(Forward, word)),
            Named::Enter if !command && !modifiers.alt() => Some(Action::Newline),
            Named::Tab if !modifiers.control() && !modifiers.alt() => Some(match select {
                true => Action::Outdent,
                false => Action::Indent,
            }),
            Named::Space if !command && !modifiers.alt() => Some(Action::Type(" ".into())),
            _ => None,
        };
    }
    if !command || modifiers.alt() {
        return None;
    }
    match key.to_latin(physical)?.to_ascii_lowercase() {
        'a' => Some(Action::SelectAll),
        'z' if select => Some(Action::Redo),
        'z' => Some(Action::Undo),
        'y' => Some(Action::Redo),
        _ => None,
    }
}

impl<'a, Message: 'a> From<Editor<'a, Message>> for Element<'a, Message> {
    fn from(editor: Editor<'a, Message>) -> Self {
        Element::new(editor)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{core::lang::by_id, editor::theme, ui::fonts};
    use iced::{advanced::renderer::Headless, futures::executor::block_on, Pixels};

    /// Fila física más baja con tinta en una zona (columnas y filas físicas).
    ///
    /// Cuenta como tinta la mitad del punto más oscuro de la zona: los números van en gris.
    fn bottom(pixels: &[u8], width: usize, xs: [f32; 2], ys: [f32; 2]) -> Option<usize> {
        let paper = theme::LIGHT.background.into_rgba8()[0];
        let ink = |y: usize| {
            (xs[0] as usize..xs[1] as usize)
                .map(|x| paper.abs_diff(pixels[(y * width + x) * 4]))
                .max()
                .unwrap_or(0)
        };
        let rows = ys[0] as usize..ys[1] as usize;
        let darkest = rows.clone().map(ink).max()?;
        rows.rev().find(|y| darkest > 40 && ink(*y) > darkest / 2)
    }

    /// Dibuja el editor de verdad y mira los píxeles: cada número comparte línea base con
    /// su texto y todas las filas miden lo mismo, con cualquier zoom y escala de pantalla.
    #[test]
    fn numbers_and_text_share_the_exact_baseline_at_every_zoom_and_scale() {
        fonts::load();
        // Las cifras 1, 2, 4 y 7 y la H tienen la base plana.
        let text = "H\nH 👍 日本\n\nH\n\n\nH ñ → ✓\n";
        let origin = Vector::new(7.3, 41.7);
        for lang in ["text", "rust"] {
            for scale in [1.0, 1.25, 1.5, 1.75, 2.0] {
                for size in 11..=24 {
                    let mut doc = Document::new(text.into(), true, by_id(lang), theme::LIGHT);
                    doc.set_scale(scale);
                    doc.set_font_size(size as f32);
                    doc.buffer.move_to(1, false);
                    let mut renderer: Renderer =
                        block_on(<Renderer as Headless>::new(fonts::UI, Pixels(14.0), None))
                            .unwrap();
                    let mut widget = editor(&doc, Id::new("e"), |_| ());
                    let mut tree = Tree::new(&widget as &dyn Widget<(), Theme, Renderer>);
                    let limits = layout::Limits::new(Size::ZERO, Size::new(500.0, 420.0));
                    let node = Widget::layout(&mut widget, &mut tree, &renderer, &limits);
                    let layout = Layout::with_offset(origin, &node);
                    let area = layout.bounds();
                    let style = renderer::Style {
                        text_color: Color::BLACK,
                    };
                    let cursor = mouse::Cursor::Unavailable;
                    Widget::draw(
                        &widget,
                        &tree,
                        &mut renderer,
                        &Theme::Light,
                        &style,
                        layout,
                        cursor,
                        &area,
                    );
                    let width = (520.0 * scale) as u32;
                    let height = (470.0 * scale) as u32;
                    let pixels = renderer.screenshot(
                        Size::new(width, height),
                        scale,
                        theme::LIGHT.background,
                    );

                    let view = doc.view.borrow();
                    let (rope, lh) = (doc.buffer.rope(), view.line_height());
                    let text_x = view.text_x(rope) + origin.x;
                    let number_x = origin.x + view.gutter(rope) - 10.0 - size as f32 * 0.53;
                    let first = origin.y + 18.0;
                    let mut bases = Vec::new();
                    for line in [0, 1, 3, 6] {
                        let y = first + line as f32 * lh;
                        let ys = [(y * scale).round(), ((y + lh) * scale).round()];
                        let find = |x: f32, w: f32| {
                            bottom(&pixels, width as usize, [x * scale, (x + w) * scale], ys)
                        };
                        let context = format!(
                            "{lang}, {size} px al {} %, línea {}",
                            scale * 100.0,
                            line + 1
                        );
                        let number = find(number_x, size as f32 * 0.53).expect(&context);
                        let letter = find(text_x, size as f32 * 0.6).expect(&context);
                        assert_eq!(number, letter, "{context}");
                        bases.push((line, letter));
                    }
                    let row = (lh * scale).round() as usize;
                    for (line, base) in &bases {
                        assert_eq!(base - bases[0].1, line * row, "{lang}, {size} px, {scale}");
                    }
                }
            }
        }
    }
}
