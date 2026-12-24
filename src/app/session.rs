//! Sesión y borradores: se escriben tras una pausa y solo si cambió algo.

use super::{background, Answer, App, Message, Shared, Tab, TabId};
use crate::core::{
    error::Error,
    session::{Session, SessionStore},
};
use iced::Task;
use ropey::Rope;
use std::{
    collections::BTreeSet,
    path::PathBuf,
    sync::{Arc, Mutex, PoisonError},
    time::Instant,
};

pub type Drafts = BTreeSet<TabId>;
type Store = Arc<Mutex<SessionStore>>;

/// Desde este tamaño el borrador espera más, para no escribir decenas de MB por tecla.
const LARGE: usize = 5_000_000;

pub struct Restored {
    pub tabs: Vec<Tab>,
    pub active: TabId,
    pub store: Option<Store>,
    pub template: Session,
    pub error: Option<Error>,
}

pub fn restore(data: Option<PathBuf>) -> Restored {
    let opened = data
        .ok_or_else(|| Error::Invalid("no hay carpeta de datos".into()))
        .and_then(|dir| {
            let mut store = SessionStore::new(dir)?;
            let session = store.load()?;
            Ok((store, session))
        });
    let (store, session, error) = match opened {
        Ok((store, session)) => (Some(Arc::new(Mutex::new(store))), session, None),
        Err(e) => (None, None, Some(e)),
    };
    let mut template = session.unwrap_or_else(|| Session::new(Vec::new(), None));
    let mut tabs: Vec<Tab> = template.tabs.drain(..).map(Tab::restore).collect();
    if tabs.is_empty() {
        tabs.push(Tab::untitled(&[]));
    }
    let active = template
        .active
        .take()
        .filter(|id| tabs.iter().any(|t| t.id == *id))
        .unwrap_or_else(|| tabs[0].id.clone());
    Restored {
        tabs,
        active,
        store,
        template,
        error,
    }
}

/// Todo lo que hace falta para escribir, sin depender ya de la app.
pub struct Snapshot {
    store: Option<Store>,
    session: Session,
    drafts: Vec<(TabId, Rope)>,
}

impl Snapshot {
    pub fn write(self) -> Result<(), Error> {
        let store = self
            .store
            .ok_or_else(|| Error::Invalid("la sesión no se pudo leer al abrir".into()))?;
        let mut store = store.lock().unwrap_or_else(PoisonError::into_inner);
        // Primero los borradores: el índice nunca apunta a un texto que no existe.
        for (id, text) in &self.drafts {
            store.write_draft(id, text)?;
        }
        store.save(&self.session)?;
        Ok(())
    }
}

impl App {
    /// Los borradores de las pestañas que cumplan `wanted`.
    pub fn snapshot(&self, wanted: impl Fn(&str) -> bool) -> Snapshot {
        let mut session = self.template.clone();
        session.tabs = self.tabs.iter().map(Tab::snapshot).collect();
        session.active = Some(self.active.clone());
        let drafts = self
            .tabs
            .iter()
            .filter(|t| wanted(&t.id) && t.is_dirty())
            .filter_map(|t| Some((t.id.clone(), t.doc()?.buffer().rope().clone())))
            .collect();
        Snapshot {
            store: self.store.clone(),
            session,
            drafts,
        }
    }

    /// Pestañas abiertas, cerradas o con otras propiedades. Mover el cursor o cambiar
    /// de pestaña no pasa por aquí: eso se guarda con el siguiente cambio o al salir.
    pub fn layout_changed(&mut self) {
        if self.store.is_some() {
            self.autosave.layout_changed(Instant::now());
        }
    }

    pub fn draft_changed(&mut self) {
        if self.store.is_none() {
            return;
        }
        let size = self.doc().map_or(0, |d| d.buffer().rope().len_bytes());
        let id = self.active.clone();
        self.autosave
            .text_changed(&id, size > LARGE, Instant::now());
    }

    pub fn write_session(&mut self, now: bool) -> Task<Message> {
        // Las escrituras no se cruzan: la siguiente sale al terminar esta.
        if self.writing {
            return Task::none();
        }
        let Some(ids) = self.autosave.take(Instant::now(), now) else {
            return Task::none();
        };
        self.writing = true;
        let snapshot = self.snapshot(|id| ids.contains(id));
        background(
            move || snapshot.write().map_err(Arc::new),
            move |result| Message::SessionWritten(result, ids.clone()),
        )
    }

    pub fn session_written(&mut self, result: Shared<()>, drafts: Drafts) -> Task<Message> {
        self.writing = false;
        let failed_before = std::mem::replace(&mut self.session_failed, result.is_err());
        let Err(error) = result else {
            return Task::none();
        };
        self.autosave.retry(drafts, Instant::now());
        match failed_before {
            true => Task::none(),
            false => self.notify(format!("No se pudo guardar la sesión: {error}"), true),
        }
    }

    /// Anota el cursor de la pestaña que se deja, por si su texto se descarga.
    pub fn keep_cursor(&mut self) {
        let tab = self.tab_mut();
        if let Some(cursor) = tab.doc().map(|d| d.buffer().cursor_utf16()) {
            tab.cursor = cursor;
        }
    }

    pub fn close_window(&mut self) -> Task<Message> {
        // Un guardado a medias termina antes de salir.
        if !self.saving.is_empty() {
            self.quit_after_save = true;
            return Task::none();
        }
        let written = self.snapshot(|_| true).write();
        if written.is_ok() || !self.tabs.iter().any(Tab::is_dirty) {
            return iced::exit();
        }
        self.ask(
            "¿Cerrar y perder los cambios?".into(),
            "No se pudieron guardar los borradores. Guarda tus archivos antes de salir.".into(),
            vec![Answer {
                label: "Cerrar sin guardar".into(),
                danger: true,
                message: Message::Quit,
            }],
        )
    }
}
