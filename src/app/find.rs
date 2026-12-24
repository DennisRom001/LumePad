//! Barra de búsqueda. Lo que se busca se conserva al cambiar de pestaña.

use super::{background, App, Message};
use crate::editor::search;
use iced::Task;
use std::{
    ops::Range,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
};

/// Hasta aquí se busca al momento; en textos mayores, en otro hilo.
const INSTANT: usize = 1 << 20;
const LIMIT: usize = 1_000_000;

#[derive(Debug, Clone, Default)]
pub struct Query {
    pub search: String,
    pub replace: String,
    pub case_sensitive: bool,
    pub regexp: bool,
}

impl Query {
    fn compile(&self) -> Option<search::Query> {
        search::Query::new(&self.search, self.case_sensitive, self.regexp)
    }
}

#[derive(Default)]
pub struct Find {
    pub replace: bool,
    /// La búsqueda en curso; cancelarla evita trabajo inútil al seguir escribiendo.
    running: Option<Arc<AtomicBool>>,
    ticket: u64,
}

impl Drop for Find {
    fn drop(&mut self) {
        self.cancel();
    }
}

impl Find {
    fn cancel(&mut self) {
        if let Some(cancel) = self.running.take() {
            cancel.store(true, Ordering::Relaxed);
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Go {
    Next,
    Previous,
}

impl App {
    /// Vuelve a buscar: cambió el texto, lo buscado o la pestaña.
    pub fn search(&mut self) -> Task<Message> {
        let query = self.query.compile();
        self.nonce += 1;
        let ticket = self.nonce;
        let Some(find) = &mut self.find else {
            return Task::none();
        };
        find.cancel();
        find.ticket = ticket;
        let index = self.index(&self.active).unwrap_or(0);
        let Some(doc) = self.tabs[index].doc_mut() else {
            return Task::none();
        };
        let Some(query) = query else {
            doc.set_matches(Vec::new());
            return Task::none();
        };
        let text = doc.buffer().rope().clone();
        let cancel = Arc::new(AtomicBool::new(false));
        if text.len_bytes() <= INSTANT {
            doc.set_matches(search::find_all(&text, &query, LIMIT, &cancel));
            return Task::none();
        }
        doc.set_matches(Vec::new());
        if let Some(find) = &mut self.find {
            find.running = Some(cancel.clone());
        }
        background(
            move || search::find_all(&text, &query, LIMIT, &cancel),
            move |matches| Message::Found(ticket, matches),
        )
    }

    pub fn found(&mut self, ticket: u64, matches: Vec<Range<usize>>) {
        let Some(find) = self.find.as_mut().filter(|f| f.ticket == ticket) else {
            return;
        };
        find.running = None;
        if let Some(doc) = self.doc_mut() {
            doc.set_matches(matches);
        }
    }

    pub fn find_go(&mut self, go: Go) {
        let Some(query) = self.query.compile() else {
            return;
        };
        let Some(doc) = self.doc_mut() else {
            return;
        };
        let (rope, at) = (doc.buffer().rope(), doc.buffer().selection().range());
        let hit = match go {
            Go::Next => search::find_next(rope, &query, at.end),
            Go::Previous => match doc.matches() {
                // La lista completa evita volver a recorrer el documento.
                all if !all.is_empty() && all.len() < LIMIT => {
                    let before = all.partition_point(|m| m.end <= at.start);
                    all.get(before.checked_sub(1).unwrap_or(all.len() - 1))
                        .cloned()
                }
                _ => search::find_prev(rope, &query, at.start),
            },
        };
        if let Some(hit) = hit {
            doc.select(hit);
        }
    }

    /// Reemplaza la coincidencia seleccionada y pasa a la siguiente.
    pub fn replace_next(&mut self) -> Task<Message> {
        let Some(query) = self.query.compile() else {
            return Task::none();
        };
        let with = self.query.replace.clone();
        let Some(doc) = self.doc_mut() else {
            return Task::none();
        };
        let range = doc.buffer().selection().range();
        let rope = doc.buffer().rope();
        // Se busca en el sitio: `^` o `\b` dependen de lo que haya alrededor.
        let hit = !range.is_empty()
            && search::find_next(rope, &query, range.start) == Some(range.clone());
        let mut task = Task::none();
        if hit {
            let (text, count) = search::replace_all(&rope.slice(range).into(), &query, &with);
            if count == 1 {
                doc.perform(crate::editor::Action::Paste(text.to_string()));
                task = self.text_changed();
            }
        }
        self.find_go(Go::Next);
        task
    }

    pub fn replace_all(&mut self) -> Task<Message> {
        let Some(query) = self.query.compile() else {
            return Task::none();
        };
        let with = self.query.replace.clone();
        let Some(doc) = self.doc_mut() else {
            return Task::none();
        };
        let (text, count) = search::replace_all(doc.buffer().rope(), &query, &with);
        if count == 0 {
            return Task::none();
        }
        doc.replace_all(text);
        let changed = self.text_changed();
        let text = match count {
            1 => "1 reemplazo".into(),
            _ => format!("{count} reemplazos"),
        };
        Task::batch([changed, self.notify(text, false)])
    }

    /// Texto bajo el campo y si indica un problema.
    pub fn find_status(&self) -> (String, bool) {
        if self.query.search.is_empty() {
            return (String::new(), false);
        }
        if self.query.compile().is_none() {
            return ("Regex no válida".into(), true);
        }
        let Some((find, doc)) = self.find.as_ref().zip(self.doc()) else {
            return (String::new(), false);
        };
        if find.running.is_some() {
            return ("Buscando…".into(), false);
        }
        let matches = doc.matches();
        let more = if matches.len() == LIMIT { "+" } else { "" };
        let total = matches.len();
        let selection = doc.buffer().selection().range();
        match matches.binary_search_by_key(&selection.start, |m| m.start) {
            _ if total == 0 => ("Sin resultados".into(), true),
            Ok(i) if matches[i] == selection => (format!("{} de {total}{more}", i + 1), false),
            _ => (format!("{total}{more}"), false),
        }
    }
}
