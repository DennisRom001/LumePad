//! Deshacer y rehacer. Guarda solo lo que cambia, no copias del documento.

use crate::core::files::to_rope;
use ropey::{Rope, RopeSlice};
use std::{
    ops::Range,
    time::{Duration, Instant},
};

const LIMIT: usize = 10_000;
const PAUSE: Duration = Duration::from_millis(600);
/// Desde aquí conviene un `Rope`: comparte memoria con el documento.
const LARGE: usize = 4096;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Selection {
    pub anchor: usize,
    pub head: usize,
}

impl Selection {
    pub fn caret(at: usize) -> Self {
        Self {
            anchor: at,
            head: at,
        }
    }

    pub fn range(&self) -> Range<usize> {
        self.anchor.min(self.head)..self.anchor.max(self.head)
    }

    pub fn is_empty(&self) -> bool {
        self.anchor == self.head
    }
}

#[derive(Debug, Clone)]
pub enum Snippet {
    Small(String),
    Large(Rope),
}

impl Default for Snippet {
    fn default() -> Self {
        Self::Small(String::new())
    }
}

impl From<String> for Snippet {
    fn from(text: String) -> Self {
        match text.len() {
            0..LARGE => Self::Small(text),
            _ => Self::Large(Rope::from(text)),
        }
    }
}

impl From<Rope> for Snippet {
    fn from(text: Rope) -> Self {
        Self::Large(text)
    }
}

impl Snippet {
    /// Texto que viene de fuera: unifica los saltos de línea.
    pub fn normalized(text: &str) -> Self {
        match text.contains('\r') || text.len() >= LARGE {
            true => Self::from_rope(to_rope(text)),
            false => Self::Small(text.to_owned()),
        }
    }

    fn from_rope(rope: Rope) -> Self {
        match rope.len_bytes() {
            0..LARGE => Self::Small(rope.to_string()),
            _ => Self::Large(rope),
        }
    }

    pub fn from_slice(slice: RopeSlice) -> Self {
        match slice.len_bytes() {
            0..LARGE => Self::Small(slice.to_string()),
            _ => Self::Large(Rope::from(slice)),
        }
    }

    pub fn len_chars(&self) -> usize {
        match self {
            Self::Small(s) => s.chars().count(),
            Self::Large(r) => r.len_chars(),
        }
    }

    pub fn is_empty(&self) -> bool {
        match self {
            Self::Small(s) => s.is_empty(),
            Self::Large(r) => r.len_bytes() == 0,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Edit {
    pub at: usize,
    pub removed: Snippet,
    pub inserted: Snippet,
}

fn swap(rope: &mut Rope, at: usize, old: &Snippet, new: &Snippet) {
    rope.remove(at..at + old.len_chars());
    match new {
        Snippet::Small(s) => rope.insert(at, s),
        // Unir árboles no copia el texto, así que pegar algo enorme es inmediato.
        Snippet::Large(r) => {
            let tail = rope.split_off(at);
            rope.append(r.clone());
            rope.append(tail);
        }
    }
}

impl Edit {
    pub fn apply(&self, rope: &mut Rope) {
        swap(rope, self.at, &self.removed, &self.inserted);
    }

    fn revert(&self, rope: &mut Rope) {
        swap(rope, self.at, &self.inserted, &self.removed);
    }
}

/// Las ediciones seguidas del mismo tipo se deshacen juntas.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Group {
    Type,
    Delete,
    Other,
}

#[derive(Debug)]
struct Entry {
    edit: Edit,
    before: Selection,
    after: Selection,
    group: Group,
    version: u64,
}

#[derive(Debug, Default)]
pub struct History {
    undo: Vec<Entry>,
    redo: Vec<Entry>,
    last: Option<Instant>,
    counter: u64,
    /// Versión anterior a la entrada más antigua que se conserva.
    base: u64,
}

impl History {
    pub fn version(&self) -> u64 {
        self.undo.last().map_or(self.base, |e| e.version)
    }

    /// Mover el cursor separa lo que se escribe antes y después.
    pub fn seal(&mut self) {
        self.last = None;
    }

    pub fn push(&mut self, edit: Edit, before: Selection, after: Selection, group: Group) {
        let now = Instant::now();
        let recent = self.last.is_some_and(|t| now - t < PAUSE);
        self.last = (group != Group::Other).then_some(now);
        self.redo.clear();
        self.counter += 1;
        let version = self.counter;
        if let Some(top) = self.undo.last_mut() {
            if recent && top.group == group && merge(&mut top.edit, &edit) {
                top.after = after;
                top.version = version;
                return;
            }
        }
        if self.undo.len() == LIMIT {
            self.base = self.undo.remove(0).version;
        }
        self.undo.push(Entry {
            edit,
            before,
            after,
            group,
            version,
        });
    }

    pub fn undo(&mut self, rope: &mut Rope) -> Option<Selection> {
        let entry = self.undo.pop()?;
        entry.edit.revert(rope);
        let selection = entry.before;
        self.redo.push(entry);
        self.last = None;
        Some(selection)
    }

    pub fn redo(&mut self, rope: &mut Rope) -> Option<Selection> {
        let entry = self.redo.pop()?;
        entry.edit.apply(rope);
        let selection = entry.after;
        self.undo.push(entry);
        self.last = None;
        Some(selection)
    }
}

/// Une una pulsación con la anterior si son contiguas.
fn merge(top: &mut Edit, new: &Edit) -> bool {
    let (Snippet::Small(inserted), Snippet::Small(removed)) = (&mut top.inserted, &mut top.removed)
    else {
        return false;
    };
    let (Snippet::Small(new_in), Snippet::Small(new_out)) = (&new.inserted, &new.removed) else {
        return false;
    };
    if new_out.is_empty() && !new_in.contains('\n') {
        if inserted.len() < LARGE && new.at == top.at + inserted.chars().count() {
            inserted.push_str(new_in);
            return true;
        }
    } else if new_in.is_empty() && inserted.is_empty() && removed.len() < LARGE {
        if new.at == top.at {
            removed.push_str(new_out);
            return true;
        }
        if new.at + new_out.chars().count() == top.at {
            removed.insert_str(0, new_out);
            top.at = new.at;
            return true;
        }
    }
    false
}
