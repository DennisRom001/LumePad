//! Editor de texto: solo maqueta y dibuja las líneas visibles.

pub mod buffer;
pub mod highlight;
pub mod history;
pub mod search;
pub mod theme;
mod view;
mod widget;

pub use widget::editor;

use crate::core::lang::Lang;
use buffer::{Buffer, Dir};
use history::{Group, Snippet};
use iced::Point;
use ropey::Rope;
use std::{cell::RefCell, ops::Range};
use theme::Palette;
use view::View;

/// Desde este tamaño (10 MB) no se ajustan las líneas salvo que se pida.
pub const LARGE_FILE: usize = 10 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Motion {
    Char(Dir),
    Word(Dir),
    Rows(isize),
    Page(Dir),
    RowEdge(Dir),
    Document(Dir),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    Type(String),
    Paste(String),
    Newline,
    Delete(Dir, bool),
    /// Borra la selección o, sin ella, la línea (después de copiarla).
    Cut,
    Indent,
    Outdent,
    Move(Motion, bool),
    SelectAll,
    /// Punto relativo al editor; `true` extiende la selección.
    Press(Point, bool),
    SelectWord(Point),
    SelectLine(Point),
    Scroll(f32, f32),
    ScrollTo(f64),
    Undo,
    Redo,
}

/// Un documento abierto. Solo el visible tiene texto maquetado en memoria.
pub struct Document {
    buffer: Buffer,
    view: RefCell<View>,
    /// Columna que se intenta mantener al subir y bajar.
    goal: Option<f32>,
    matches: Vec<Range<usize>>,
}

impl Document {
    pub fn new(text: Rope, on_disk: bool, lang: &'static Lang, palette: Palette) -> Self {
        let mut view = View::new(lang, palette);
        view.wrap &= text.len_bytes() < LARGE_FILE;
        Self {
            buffer: Buffer::new(text, on_disk),
            view: RefCell::new(view),
            goal: None,
            matches: Vec::new(),
        }
    }

    pub fn buffer(&self) -> &Buffer {
        &self.buffer
    }

    pub fn buffer_mut(&mut self) -> &mut Buffer {
        &mut self.buffer
    }

    pub fn set_wrap(&mut self, wrap: bool) {
        let view = self.view.get_mut();
        if view.wrap != wrap {
            view.wrap = wrap;
            self.reveal();
        }
    }

    pub fn set_numbers(&mut self, numbers: bool) {
        self.view.get_mut().numbers = numbers;
    }

    pub fn set_lang(&mut self, lang: &'static Lang) {
        self.view.get_mut().lang = lang;
    }

    /// Libera lo maquetado; se rehace solo al volver a dibujarse.
    pub fn rest(&mut self) {
        self.view.get_mut().rest();
    }

    pub fn set_font_size(&mut self, size: f32) {
        self.view.get_mut().font_size = size;
    }

    /// Escala real de la pantalla, para alinear el texto a píxeles físicos.
    pub fn set_scale(&mut self, scale: f32) {
        self.view.get_mut().scale = scale;
    }

    pub fn set_palette(&mut self, palette: Palette) {
        self.view.get_mut().palette = palette;
    }

    /// Resultados de búsqueda que se resaltan, en orden.
    pub fn set_matches(&mut self, matches: Vec<Range<usize>>) {
        self.matches = matches;
    }

    pub fn matches(&self) -> &[Range<usize>] {
        &self.matches
    }

    pub fn select(&mut self, range: Range<usize>) {
        self.buffer.set_selection(range.start, range.end);
        self.reveal();
    }

    /// Reemplaza todo el texto en un solo paso de deshacer.
    pub fn replace_all(&mut self, text: Rope) {
        let head = self.buffer.selection().head;
        let len = self.buffer.rope().len_chars();
        self.buffer
            .replace(0..len, Snippet::from(text), Group::Other);
        self.buffer.move_to(head, false);
        self.matches.clear();
        self.reveal();
    }

    pub fn reveal(&mut self) {
        let at = self.buffer.selection().head;
        self.view.get_mut().reveal(self.buffer.rope(), at);
    }

    /// Lo que copia Ctrl+C: la selección o, sin ella, la línea completa.
    pub fn copy_text(&self) -> String {
        let rope = self.buffer.rope();
        let selection = self.buffer.selection();
        if !selection.is_empty() {
            return self.buffer.selected().to_string();
        }
        let line = rope.line(rope.char_to_line(selection.head)).to_string();
        format!("{}\n", line.trim_end_matches('\n'))
    }

    /// Devuelve si cambió el texto.
    pub fn perform(&mut self, action: Action) -> bool {
        let before = self.buffer.version();
        let goal = self.goal.take();
        let view = self.view.get_mut();
        match action {
            Action::Scroll(dx, dy) => {
                view.scroll(self.buffer.rope(), dx, dy);
                self.goal = goal;
                return false;
            }
            Action::ScrollTo(fraction) => {
                view.scroll_to(self.buffer.rope(), fraction);
                self.goal = goal;
                return false;
            }
            Action::Type(text) => self.buffer.insert(&text, Group::Type),
            Action::Paste(text) => self.buffer.insert(&text, Group::Other),
            Action::Newline => self.buffer.newline(),
            Action::Delete(dir, word) => self.buffer.delete(dir, word),
            Action::Cut => {
                if self.buffer.selection().is_empty() {
                    self.buffer.select_line(self.buffer.selection().head);
                }
                self.buffer.insert("", Group::Other);
            }
            Action::Indent => self.buffer.indent(),
            Action::Outdent => self.buffer.outdent(),
            Action::SelectAll => {
                self.buffer.select_all();
                return false;
            }
            Action::Press(point, select) => {
                let at = view.hit(self.buffer.rope(), point);
                self.buffer.move_to(at, select);
            }
            Action::SelectWord(point) => {
                let at = view.hit(self.buffer.rope(), point);
                self.buffer.select_word(at);
            }
            Action::SelectLine(point) => {
                let at = view.hit(self.buffer.rope(), point);
                self.buffer.select_line(at);
                return false;
            }
            Action::Undo => {
                self.buffer.undo();
            }
            Action::Redo => {
                self.buffer.redo();
            }
            Action::Move(motion, select) => self.goal = self.motion(motion, select, goal),
        }
        self.reveal();
        let changed = self.buffer.version() != before;
        if changed {
            // Las posiciones ya no valen; quien busca vuelve a calcularlas.
            self.matches.clear();
        }
        changed
    }

    fn motion(&mut self, motion: Motion, select: bool, goal: Option<f32>) -> Option<f32> {
        let view = self.view.get_mut();
        let rope = self.buffer.rope();
        let selection = self.buffer.selection();
        let head = selection.head;
        let mut keep = None;
        let to = match motion {
            // Sin mayúsculas, una flecha colapsa la selección en su borde.
            Motion::Char(dir) if !select && !selection.is_empty() => match dir {
                Dir::Back => selection.range().start,
                Dir::Forward => selection.range().end,
            },
            Motion::Char(dir) => self.buffer.step(head, dir),
            Motion::Word(dir) => self.buffer.word(head, dir),
            Motion::RowEdge(dir) => view.row_edge(rope, head, dir == Dir::Forward),
            Motion::Document(Dir::Back) => 0,
            Motion::Document(Dir::Forward) => rope.len_chars(),
            Motion::Rows(_) | Motion::Page(_) => {
                let rows = match motion {
                    Motion::Rows(n) => n,
                    Motion::Page(Dir::Back) => -view.page_rows(),
                    _ => view.page_rows(),
                };
                let (to, x) = view.vertical(rope, head, rows, goal);
                keep = Some(x);
                to
            }
        };
        self.buffer.move_to(to, select);
        keep
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::lang::by_id;
    use iced::Size;

    fn doc(text: &str, lang: &str, width: f32) -> Document {
        let mut d = Document::new(text.into(), true, by_id(lang), theme::LIGHT);
        d.view.get_mut().size = Size::new(width, 400.0);
        d
    }

    fn head(d: &Document) -> usize {
        d.buffer.selection().head
    }

    fn go(d: &mut Document, m: Motion) -> usize {
        d.perform(Action::Move(m, false));
        head(d)
    }

    /// Lo visible cubre la ventana sin huecos, y el cursor está dentro.
    fn check(d: &Document) {
        let rope = d.buffer.rope();
        let mut view = d.view.borrow_mut();
        let visible = view.visible(rope);
        for pair in visible.windows(2) {
            assert!((pair[0].y + pair[0].height - pair[1].y).abs() < 0.1);
            assert!(pair[0].block < pair[1].block);
        }
        assert!(visible.len() < 60);
        let caret = view.caret(rope, &visible, head(d)).expect("cursor visible");
        assert!(
            caret.y >= -1.0 && caret.y + caret.height <= 401.0,
            "{caret:?}"
        );
        assert_eq!(d.buffer.position().0, rope.char_to_line(head(d)) + 1);
    }

    #[test]
    fn vertical_moves_keep_the_column() {
        let mut d = doc("abcdef\nab\nabcdef", "rust", 600.0);
        d.buffer.move_to(5, false);
        assert_eq!(go(&mut d, Motion::Rows(1)), 9);
        assert_eq!(go(&mut d, Motion::Rows(1)), 15);
        assert_eq!(go(&mut d, Motion::Rows(1)), 16);
        assert_eq!(go(&mut d, Motion::Rows(-9)), 0);
    }

    #[test]
    fn wrapped_rows_are_navigable() {
        let text = "palabra ".repeat(60);
        let mut d = doc(&text, "text", 400.0);
        let end = go(&mut d, Motion::RowEdge(Dir::Forward));
        assert!(end > 10 && end < 100, "{end}");
        assert_eq!(go(&mut d, Motion::RowEdge(Dir::Back)), 0);
        let mut last = 0;
        for _ in 0..200 {
            let at = go(&mut d, Motion::Rows(1));
            if at == last {
                break;
            }
            assert!(at > last);
            last = at;
            check(&d);
        }
        assert_eq!(last, text.len());
    }

    #[test]
    fn clicking_where_the_caret_is_drawn_returns_to_it() {
        for (text, lang) in [
            (
                "uno dos\n\ttabulado ñ\n👩‍👩‍👧 emoji 日本\n\nfin -> != ==",
                "text",
            ),
            ("fn a() -> b != c {\n\tx\n}\n", "rust"),
        ] {
            let mut d = doc(text, lang, 600.0);
            let mut at = 0;
            loop {
                d.buffer.move_to(at, false);
                let caret = {
                    let rope = d.buffer.rope();
                    let mut view = d.view.borrow_mut();
                    let visible = view.visible(rope);
                    view.caret(rope, &visible, at).unwrap()
                };
                d.perform(Action::Press(Point::new(caret.x, caret.center_y()), false));
                assert_eq!(head(&d), at, "{text:?}");
                let next = d.buffer.step(at, Dir::Forward);
                if next == at {
                    break;
                }
                at = next;
            }
        }
    }

    #[test]
    fn a_giant_single_line_is_split_and_navigable() {
        let text = "0123456789 ".repeat(200_000);
        let mut d = doc(&text, "json", 700.0);
        for m in [
            Motion::Rows(3),
            Motion::Page(Dir::Forward),
            Motion::Document(Dir::Forward),
            Motion::Page(Dir::Back),
            Motion::Document(Dir::Back),
        ] {
            go(&mut d, m);
            check(&d);
        }
        d.perform(Action::ScrollTo(0.5));
        d.perform(Action::Press(Point::new(200.0, 200.0), false));
        assert!((0.45..0.55).contains(&(head(&d) as f64 / text.len() as f64)));
        d.perform(Action::Type("x".into()));
        check(&d);
    }

    #[test]
    fn caret_stays_visible_through_random_actions() {
        let mut text = String::new();
        for i in 0..3000 {
            text.push_str(&"palabra ñ ".repeat(i % 37));
            text.push('\n');
        }
        for lang in ["text", "rust"] {
            let mut d = doc(&text, lang, 500.0);
            let mut seed = 11usize;
            for _ in 0..600 {
                seed = seed
                    .wrapping_mul(6364136223846793005)
                    .wrapping_add(1442695040888963407);
                let dir = if seed >> 40 & 1 == 0 {
                    Dir::Back
                } else {
                    Dir::Forward
                };
                let action = match seed >> 50 & 15 {
                    0 => Action::Move(Motion::Document(dir), false),
                    1..=4 => Action::Move(Motion::Page(dir), seed >> 45 & 1 == 0),
                    5 => Action::Newline,
                    6 => Action::Delete(dir, true),
                    7 => Action::Paste("línea\n".repeat(50)),
                    8 => Action::Undo,
                    9 => Action::Redo,
                    10 => Action::Cut,
                    11 => {
                        d.perform(Action::ScrollTo((seed >> 33 & 1023) as f64 / 1023.0));
                        Action::Press(Point::new(100.0, 150.0), false)
                    }
                    _ => Action::Move(Motion::Rows(seed as isize >> 60), false),
                };
                d.perform(action);
                check(&d);
            }
        }
    }

    #[test]
    fn scrolling_reaches_both_ends_and_stops() {
        let text = "línea de prueba\n".repeat(500);
        let mut d = doc(&text, "rust", 500.0);
        d.perform(Action::Scroll(0.0, 1e6));
        let end = d.view.borrow_mut().visible(d.buffer.rope());
        assert_eq!(end.last().unwrap().block.line, 500);
        let bar = d.view.borrow().scrollbar(d.buffer.rope(), &end).unwrap();
        assert!((bar.0 + bar.1 - 1.0).abs() < 0.01, "{bar:?}");
        d.perform(Action::Scroll(0.0, -1e6));
        let start = d.view.borrow_mut().visible(d.buffer.rope());
        assert_eq!((start[0].block.line, start[0].y), (0, 18.0));
    }

    #[test]
    fn cut_without_selection_takes_the_line() {
        let mut d = doc("a\nb\nc", "text", 500.0);
        d.buffer.move_to(2, false);
        assert_eq!(d.copy_text(), "b\n");
        assert!(d.perform(Action::Cut));
        assert_eq!(d.buffer.rope(), "a\nc");
    }
}
