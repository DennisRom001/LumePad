//! Texto, cursor y selección. No sabe nada de píxeles.

use super::history::{Edit, Group, History, Selection, Snippet};
use ropey::{Rope, RopeSlice};
use std::ops::Range;
use unicode_segmentation::UnicodeSegmentation;

/// Un grupo de caracteres visible no pasa de esto; así no se recorre una línea enorme.
const CLUSTER: usize = 64;
const COMPARE_LIMIT: usize = 1_000_000;
pub const TAB: usize = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dir {
    Back,
    Forward,
}

#[derive(Debug, Default)]
pub struct Buffer {
    rope: Rope,
    sel: Selection,
    history: History,
    /// Texto en disco y su punto del historial; `None` si se desconoce (borrador).
    saved: Option<(Rope, u64)>,
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// Longitud en caracteres de la línea, sin el salto.
pub fn line_len(rope: &Rope, line: usize) -> usize {
    let slice = rope.line(line);
    let n = slice.len_chars();
    n - usize::from(n > 0 && slice.char(n - 1) == '\n')
}

impl Buffer {
    pub fn new(rope: Rope, on_disk: bool) -> Self {
        Self {
            saved: on_disk.then(|| (rope.clone(), 0)),
            rope,
            ..Self::default()
        }
    }

    pub fn rope(&self) -> &Rope {
        &self.rope
    }

    pub fn selection(&self) -> Selection {
        self.sel
    }

    /// Cambia con cada edición y vuelve al mismo valor al deshacerla.
    pub fn version(&self) -> u64 {
        self.history.version()
    }

    pub fn selected(&self) -> RopeSlice<'_> {
        self.rope.slice(self.sel.range())
    }

    pub fn set_selection(&mut self, anchor: usize, head: usize) {
        let len = self.rope.len_chars();
        self.sel = Selection {
            anchor: anchor.min(len),
            head: head.min(len),
        };
        self.history.seal();
    }

    pub fn move_to(&mut self, head: usize, select: bool) {
        self.set_selection(if select { self.sel.anchor } else { head }, head);
    }

    /// El cursor en las unidades de `session.json` (UTF-16).
    pub fn cursor_utf16(&self) -> usize {
        self.rope.char_to_utf16_cu(self.sel.head)
    }

    pub fn set_cursor_utf16(&mut self, cursor: usize) {
        let at = self
            .rope
            .utf16_cu_to_char(cursor.min(self.rope.len_utf16_cu()));
        self.move_to(at, false);
    }

    /// Línea y columna del cursor, desde 1.
    pub fn position(&self) -> (usize, usize) {
        let line = self.rope.char_to_line(self.sel.head);
        (line + 1, self.sel.head - self.rope.line_to_char(line) + 1)
    }

    pub fn is_modified(&self) -> bool {
        match &self.saved {
            Some((_, version)) if *version == self.version() => false,
            Some((text, _)) => {
                text.len_bytes() != self.rope.len_bytes()
                    || text.len_bytes() >= COMPARE_LIMIT
                    || *text != self.rope
            }
            None => self.rope.len_chars() > 0,
        }
    }

    /// Se llama al terminar de guardar con lo que se escribió, que puede no ser lo último.
    pub fn mark_saved(&mut self, text: Rope, version: u64) {
        self.saved = Some((text, version));
    }

    pub fn replace(&mut self, range: Range<usize>, text: Snippet, group: Group) {
        if range.is_empty() && text.is_empty() {
            return;
        }
        let edit = Edit {
            at: range.start,
            removed: Snippet::from_slice(self.rope.slice(range.clone())),
            inserted: text,
        };
        let before = self.sel;
        edit.apply(&mut self.rope);
        self.sel = Selection::caret(edit.at + edit.inserted.len_chars());
        self.history.push(edit, before, self.sel, group);
    }

    pub fn insert(&mut self, text: &str, group: Group) {
        self.replace(self.sel.range(), Snippet::normalized(text), group);
    }

    /// Salto de línea que conserva la sangría.
    pub fn newline(&mut self) {
        let start = self.sel.range().start;
        let line = self.rope.char_to_line(start);
        let indent: String = self
            .rope
            .slice(self.rope.line_to_char(line)..start)
            .chars()
            .take(256)
            .take_while(|c| matches!(c, ' ' | '\t'))
            .collect();
        self.insert(&format!("\n{indent}"), Group::Other);
    }

    pub fn delete(&mut self, dir: Dir, word: bool) {
        let mut range = self.sel.range();
        if range.is_empty() {
            let other = match word {
                true => self.word(range.start, dir),
                false => self.step(range.start, dir),
            };
            range = other.min(range.start)..other.max(range.start);
        }
        let group = if word { Group::Other } else { Group::Delete };
        self.replace(range, Snippet::default(), group);
    }

    /// Un carácter visible a la izquierda o derecha (un emoji compuesto cuenta como uno).
    pub fn step(&self, at: usize, dir: Dir) -> usize {
        match dir {
            Dir::Back => {
                let line = self.rope.line_to_char(self.rope.char_to_line(at));
                if at == line {
                    return at.saturating_sub(1);
                }
                let text = self.rope.slice(line.max(at.saturating_sub(CLUSTER))..at);
                let text = text.to_string();
                at - text
                    .graphemes(true)
                    .next_back()
                    .map_or(1, |g| g.chars().count())
            }
            Dir::Forward => {
                let end = self.rope.len_chars().min(at + CLUSTER);
                let text = self.rope.slice(at..end).to_string();
                at + text.graphemes(true).next().map_or(0, |g| g.chars().count())
            }
        }
    }

    pub fn word(&self, at: usize, dir: Dir) -> usize {
        let mut chars = self.rope.chars_at(at);
        if dir == Dir::Back {
            chars.reverse();
        }
        let mut n = 0;
        let mut kind = None;
        for c in chars {
            if c == '\n' && n > 0 {
                break;
            }
            n += 1;
            if c == '\n' {
                break;
            }
            match kind {
                None if c.is_whitespace() => {}
                None => kind = Some(is_word(c)),
                Some(k) if c.is_whitespace() || is_word(c) != k => {
                    n -= 1;
                    break;
                }
                Some(_) => {}
            }
        }
        match dir {
            Dir::Back => at - n,
            Dir::Forward => at + n,
        }
    }

    pub fn select_word(&mut self, at: usize) {
        let line = self.rope.char_to_line(at);
        let start = self.rope.line_to_char(line);
        let end = start + line_len(&self.rope, line);
        let class = |c: char| (is_word(c), c.is_whitespace());
        let Some(kind) = (at < end)
            .then(|| self.rope.char(at))
            .or_else(|| (at > start).then(|| self.rope.char(at - 1)))
            .map(class)
        else {
            return self.move_to(at, false);
        };
        let mut back = self.rope.chars_at(at);
        back.reverse();
        let left = back.take(at - start).take_while(|c| class(*c) == kind);
        let right = self.rope.chars_at(at).take(end - at);
        let range = at - left.count()..at + right.take_while(|c| class(*c) == kind).count();
        self.set_selection(range.start, range.end);
    }

    pub fn select_line(&mut self, at: usize) {
        let line = self.rope.char_to_line(at);
        let end = self
            .rope
            .line_to_char((line + 1).min(self.rope.len_lines()));
        self.set_selection(self.rope.line_to_char(line), end);
    }

    pub fn select_all(&mut self) {
        self.set_selection(0, self.rope.len_chars());
    }

    /// Tab: con varias líneas seleccionadas las sangra; si no, inserta espacios.
    pub fn indent(&mut self) {
        let range = self.sel.range();
        if self.rope.char_to_line(range.start) == self.rope.char_to_line(range.end) {
            let column = range.start - self.rope.line_to_char(self.rope.char_to_line(range.start));
            return self.insert(&" ".repeat(TAB - column % TAB), Group::Other);
        }
        self.edit_lines(|line| match line.len_chars() {
            0 => line.to_string(),
            1 if line.char(0) == '\n' => line.to_string(),
            _ => format!("{}{line}", " ".repeat(TAB)),
        });
    }

    pub fn outdent(&mut self) {
        self.edit_lines(|line| {
            let spaces = line.chars().take(TAB).take_while(|c| *c == ' ').count();
            let cut = match line.get_char(0) {
                Some('\t') => 1,
                _ => spaces,
            };
            line.slice(cut..).to_string()
        });
    }

    fn edit_lines(&mut self, edit: impl Fn(RopeSlice) -> String) {
        let range = self.sel.range();
        let first = self.rope.char_to_line(range.start);
        let mut last = self.rope.char_to_line(range.end);
        // Una selección que acaba al inicio de una línea no la incluye.
        if last > first && self.rope.line_to_char(last) == range.end {
            last -= 1;
        }
        let start = self.rope.line_to_char(first);
        let end = self
            .rope
            .line_to_char((last + 1).min(self.rope.len_lines()));
        let text: String = (first..=last).map(|l| edit(self.rope.line(l))).collect();
        if self.rope.slice(start..end) == text.as_str() {
            return;
        }
        let caret = range.is_empty();
        let old_len = end - start;
        self.replace(start..end, Snippet::from(text), Group::Other);
        let new_len = self.sel.head - start;
        if caret {
            let at = (range.start + new_len).saturating_sub(old_len).max(start);
            self.set_selection(at, at);
        } else {
            self.set_selection(start, start + new_len);
        }
    }

    pub fn undo(&mut self) -> bool {
        self.history
            .undo(&mut self.rope)
            .map(|s| self.sel = s)
            .is_some()
    }

    pub fn redo(&mut self) -> bool {
        self.history
            .redo(&mut self.rope)
            .map(|s| self.sel = s)
            .is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn buffer(text: &str, at: usize) -> Buffer {
        let mut b = Buffer::new(text.into(), true);
        b.move_to(at, false);
        b
    }

    #[test]
    fn typing_undoes_as_one_step_and_returns_to_saved() {
        let mut b = buffer("hola", 4);
        for c in [" ", "ñ", "👩‍👩‍👧"] {
            b.insert(c, Group::Type);
        }
        assert!(b.is_modified());
        b.delete(Dir::Back, false);
        assert_eq!(b.rope(), "hola ñ");
        b.undo();
        assert_eq!(b.rope(), "hola ñ👩‍👩‍👧");
        b.undo();
        assert_eq!(
            (b.rope().to_string(), b.selection().head),
            ("hola".into(), 4)
        );
        assert!(!b.is_modified());
        assert!(!b.undo());
        b.redo();
        b.redo();
        assert_eq!(b.rope(), "hola ñ");
        assert!(!b.redo());
    }

    #[test]
    fn typing_back_to_the_saved_text_is_not_a_change() {
        let mut b = buffer("ab", 2);
        b.insert("c", Group::Type);
        b.delete(Dir::Back, false);
        assert!(!b.is_modified());
    }

    #[test]
    fn saving_while_typing_keeps_the_later_change() {
        let mut b = buffer("", 0);
        b.insert("uno", Group::Type);
        let (text, version) = (b.rope().clone(), b.version());
        b.insert(" dos", Group::Type);
        b.mark_saved(text, version);
        assert!(b.is_modified());
        b.undo();
        assert!(b.is_modified());
    }

    #[test]
    fn pasted_line_endings_are_normalized() {
        let mut b = buffer("", 0);
        b.insert("a\r\nb\rc", Group::Other);
        assert_eq!(b.rope(), "a\nb\nc");
    }

    #[test]
    fn words_and_lines() {
        let mut b = buffer("uno  dos,tres\ncuatro", 0);
        assert_eq!(b.word(0, Dir::Forward), 3);
        assert_eq!(b.word(3, Dir::Forward), 8);
        assert_eq!(b.word(13, Dir::Forward), 14);
        assert_eq!(b.word(14, Dir::Back), 13);
        assert_eq!(b.word(8, Dir::Back), 5);
        b.select_word(6);
        assert_eq!(b.selected(), "dos");
        b.select_word(13);
        assert_eq!(b.selected(), "tres");
        b.select_line(2);
        assert_eq!(b.selected(), "uno  dos,tres\n");
        b.select_line(15);
        assert_eq!(b.selected(), "cuatro");
    }

    #[test]
    fn indentation() {
        let mut b = buffer("  a", 3);
        b.newline();
        assert_eq!(b.rope(), "  a\n  ");
        let mut b = buffer("a\n\nb\nc", 0);
        b.set_selection(0, 5);
        b.indent();
        assert_eq!(b.rope(), "    a\n\n    b\nc");
        b.outdent();
        assert_eq!(b.rope(), "a\n\nb\nc");
        b.undo();
        assert_eq!(b.rope(), "    a\n\n    b\nc");
        let mut b = buffer("    ab", 5);
        b.outdent();
        assert_eq!((b.rope().to_string(), b.selection().head), ("ab".into(), 1));
    }

    #[test]
    fn cursor_uses_the_units_of_the_old_session() {
        let mut b = buffer("a👍ñ\nb", 0);
        b.set_cursor_utf16(4);
        assert_eq!(b.selection().head, 3);
        assert_eq!(b.cursor_utf16(), 4);
        b.set_cursor_utf16(999);
        assert_eq!(b.selection().head, 5);
    }

    /// Miles de ediciones al azar comparadas con una cadena normal.
    #[test]
    fn random_edits_match_a_plain_string_and_undo_completely() {
        let mut seed = 7u64;
        let mut rnd = |n: usize| {
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (seed >> 33) as usize % n
        };
        let mut b = buffer("inicio\nñandú 👍\n", 0);
        let mut plain: Vec<char> = b.rope().chars().collect();
        let original = plain.clone();
        for _ in 0..4000 {
            let (x, y) = (rnd(plain.len() + 1), rnd(plain.len() + 1));
            let y = if rnd(3) > 0 { x } else { y };
            b.set_selection(x, y);
            let r = x.min(y)..x.max(y);
            match rnd(4) {
                0 if r.is_empty() && r.start > 0 => {
                    let from = b.step(r.start, Dir::Back);
                    b.delete(Dir::Back, false);
                    plain.drain(from..r.start);
                }
                0 => {
                    b.insert("", Group::Delete);
                    plain.drain(r);
                }
                k => {
                    let text = ["x", "\n", "año 👍", "largo ".repeat(900).as_str()]
                        [if rnd(50) == 0 { 3 } else { k - 1 }]
                    .to_owned();
                    b.insert(&text, Group::Type);
                    plain.splice(r, text.chars());
                }
            }
            assert_eq!(b.rope().len_chars(), plain.len());
        }
        assert!(b.rope().chars().eq(plain.iter().copied()));
        while b.undo() {}
        assert!(b.rope().chars().eq(original));
        while b.redo() {}
        assert!(b.rope().chars().eq(plain));
    }
}
