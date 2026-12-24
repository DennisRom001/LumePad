//! Abrir, guardar y recargar archivos.

use super::{background, Answer, App, Message, Read, Shared, State, Tab, TabId};
use crate::{
    core::{
        error::Error,
        files::{self, Encoding, Eol, FileInfo, SaveHeader},
        json, lang,
        session::SessionStore,
    },
    editor::Document,
};
use iced::{window, Task};
use rfd::AsyncFileDialog;
use ropey::Rope;
use std::{
    future::Future,
    path::{Path, PathBuf},
    pin::Pin,
    sync::{Arc, Mutex, PoisonError},
};

/// Un guardado en curso, con lo que el usuario ya aceptó.
#[derive(Debug, Clone)]
pub struct SaveRequest {
    pub id: TabId,
    /// `None`: la ruta de la pestaña.
    pub path: Option<PathBuf>,
    /// Cerrar la pestaña al terminar.
    pub close: bool,
    overwrite: bool,
    unify_eol: bool,
}

impl SaveRequest {
    pub fn new(id: TabId) -> Self {
        Self {
            id,
            path: None,
            close: false,
            overwrite: false,
            unify_eol: false,
        }
    }

    /// Guardar y, si sale bien, cerrar la pestaña.
    pub fn closing(id: TabId) -> Self {
        Self {
            close: true,
            ..Self::new(id)
        }
    }
}

#[derive(Debug, Clone)]
pub enum SaveError {
    /// No se pudo escribir antes el borrador: un corte a mitad perdería el texto.
    NoBackup,
    File(Arc<Error>),
}

fn eol_name(eol: Eol) -> &'static str {
    match eol {
        Eol::Lf => "LF",
        Eol::Crlf => "CRLF",
    }
}

fn read_all(paths: Vec<PathBuf>) -> Vec<(PathBuf, Read)> {
    paths
        .into_iter()
        .map(|path| {
            let read = files::read(&path).map_err(Arc::new);
            (path, read)
        })
        .collect()
}

fn load(
    store: Option<Arc<Mutex<SessionStore>>>,
    id: &str,
    path: Option<String>,
    dirty: bool,
) -> Shared<(Option<FileInfo>, Rope)> {
    let result = match (dirty, path) {
        (true, _) => store
            .ok_or_else(|| Error::Invalid("sesión no disponible".into()))
            .and_then(|s| {
                s.lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .read_draft(id)
            })
            .map(|text| (None, text)),
        (false, Some(path)) => files::read(Path::new(&path)).map(|(i, text)| (Some(i), text)),
        (false, None) => Ok((None, Rope::new())),
    };
    result.map_err(Arc::new)
}

impl App {
    fn document(&self, tab: &Tab, text: Rope, on_disk: bool) -> Box<Document> {
        let mut doc = Document::new(text, on_disk, tab.lang, self.colors().text);
        doc.buffer_mut().set_cursor_utf16(tab.cursor);
        doc.reveal();
        Box::new(doc)
    }

    pub fn open(&mut self, paths: Vec<PathBuf>) -> Task<Message> {
        self.dragging = false;
        if paths.is_empty() {
            return Task::none();
        }
        background(move || read_all(paths), Message::Opened)
    }

    pub fn opened(&mut self, files: Vec<(PathBuf, Read)>) -> Task<Message> {
        let mut tasks = Vec::new();
        for (path, read) in files {
            let (info, text) = match read {
                Ok(read) => read,
                Err(e) => {
                    let name = path.file_name().unwrap_or(path.as_os_str());
                    let text = format!("{}: {e}", name.to_string_lossy());
                    tasks.push(self.notify(text, true));
                    continue;
                }
            };
            let key = Some(&info.key);
            if let Some(open) = self.tabs.iter().find(|t| t.key.as_ref() == key) {
                tasks.push(self.activate(open.id.clone()));
                continue;
            }
            // Una pestaña vacía sin usar se reemplaza en lugar de quedar suelta.
            let blank = self.tab().is_blank().then(|| self.active.clone());
            let mut tab = Tab::file(info);
            tab.state = State::Ready(self.document(&tab, text, true));
            let id = tab.id.clone();
            self.tabs.push(tab);
            tasks.push(self.activate(id));
            if let Some(blank) = blank {
                tasks.push(self.remove(&blank));
            }
            self.layout_changed();
        }
        Task::batch(tasks)
    }

    /// Lee el texto de una pestaña restaurada.
    pub fn load(&mut self, id: TabId) -> Task<Message> {
        let store = self.store.clone();
        let Some(tab) = self.find_tab(&id) else {
            return Task::none();
        };
        if matches!(tab.state, State::Loading | State::Ready(_)) {
            return Task::none();
        }
        let (path, dirty) = (tab.path.clone(), tab.dirty);
        if path.is_none() && !dirty {
            // Una pestaña nueva no necesita ir al disco ni parpadear.
            return self.loaded(&id, Ok((None, Rope::new())));
        }
        tab.state = State::Loading;
        let key = id.clone();
        background(
            move || load(store, &key, path, dirty),
            move |result| Message::Loaded(id.clone(), result),
        )
    }

    pub fn loaded(&mut self, id: &str, result: Shared<(Option<FileInfo>, Rope)>) -> Task<Message> {
        let Some(index) = self.index(id) else {
            return Task::none();
        };
        let state = match result {
            Ok((info, text)) => {
                let on_disk = info.is_some();
                if let Some(info) = info {
                    self.tabs[index].set_info(info);
                }
                State::Ready(self.document(&self.tabs[index], text, on_disk))
            }
            Err(e) => State::Failed(e.to_string()),
        };
        self.tabs[index].state = state;
        if self.active != id {
            return Task::none();
        }
        self.focus_editor |= self.find.is_none();
        self.search()
    }

    pub fn ask_reload(&mut self, id: TabId) -> Task<Message> {
        let tab = self.tab();
        if tab.path.is_none() {
            return Task::none();
        }
        if !tab.is_dirty() {
            return self.reload(id);
        }
        self.ask(
            format!("¿Recargar {}?", self.tab().title),
            "Se perderán los cambios que no has guardado.".into(),
            vec![Answer {
                label: "Recargar".into(),
                danger: true,
                message: Message::Reload(id),
            }],
        )
    }

    pub fn reload(&mut self, id: TabId) -> Task<Message> {
        self.close_modal();
        let Some(path) = self.find_tab(&id).and_then(|t| t.path.clone()) else {
            return Task::none();
        };
        background(
            move || files::read(Path::new(&path)).map_err(Arc::new),
            move |result| Message::Reloaded(id.clone(), result),
        )
    }

    pub fn reloaded(&mut self, id: &str, result: Read) -> Task<Message> {
        let Some(index) = self.index(id) else {
            return Task::none();
        };
        let (info, text) = match result {
            Ok(read) => read,
            Err(e) => return self.notify(format!("No se pudo recargar: {e}"), true),
        };
        let tab = &mut self.tabs[index];
        tab.cursor = tab.snapshot().cursor;
        tab.set_info(info);
        tab.eol_changed = false;
        self.tabs[index].state = State::Ready(self.document(&self.tabs[index], text, true));
        self.layout_changed();
        self.search()
    }

    pub fn format_json(&mut self) -> Task<Message> {
        let id = self.active.clone();
        let Some(doc) = self.doc() else {
            return Task::none();
        };
        let (text, version) = (doc.buffer().rope().clone(), doc.buffer().version());
        background(
            move || json::format(&text.to_string()).map(|t| Rope::from_str(&t)),
            move |result| Message::Formatted(id.clone(), version, result),
        )
    }

    pub fn formatted(
        &mut self,
        id: &str,
        version: u64,
        result: Result<Rope, (usize, usize)>,
    ) -> Task<Message> {
        let text = match result {
            Ok(text) => text,
            Err((line, column)) => {
                let text = format!("JSON no válido: revisa la línea {line}, columna {column}");
                return self.notify(text, true);
            }
        };
        // Si se siguió escribiendo, lo formateado ya no corresponde.
        if self.active != id || self.doc().is_none_or(|d| d.buffer().version() != version) {
            return Task::none();
        }
        if self.tab().lang.id == "text" {
            self.tab_mut().set_lang(lang::by_id("json"));
            self.layout_changed();
        }
        let Some(doc) = self.doc_mut().filter(|d| *d.buffer().rope() != text) else {
            return Task::none();
        };
        doc.replace_all(text);
        self.text_changed()
    }

    pub fn save(&mut self, request: SaveRequest) -> Task<Message> {
        self.modal = None;
        self.focus_editor = true;
        let Some(index) = self.index(&request.id) else {
            return Task::none();
        };
        if self.saving.contains(&request.id) {
            return Task::none();
        }
        let tab = &self.tabs[index];
        let Some(doc) = tab.doc() else {
            return Task::none();
        };
        let Some(path) = request.path.clone().or(tab.path.clone().map(Into::into)) else {
            return self.pick(request);
        };
        if tab.mixed_eol && !request.unify_eol {
            let eol = eol_name(tab.eol);
            let body = format!(
                "{} mezcla varios tipos de fin de línea. Al guardar, todos pasarán a {eol}.",
                tab.title
            );
            let answer = Answer {
                label: format!("Guardar con {eol}"),
                danger: false,
                message: Message::Save(SaveRequest {
                    unify_eol: true,
                    ..request
                }),
            };
            let title = "Se unificarán los finales de línea".into();
            return self.ask(title, body, vec![answer]);
        }
        let same = tab.path.as_ref().is_some_and(|p| Path::new(p) == path);
        let header = SaveHeader {
            path: path.to_string_lossy().into_owned(),
            encoding: tab.encoding,
            eol: tab.eol,
            expected_stamp: (same && !request.overwrite)
                .then(|| tab.stamp.clone().unwrap_or_default()),
        };
        let (text, version) = (doc.buffer().rope().clone(), doc.buffer().version());
        let backup = (!self.accepted_no_backup).then(|| self.snapshot(|id| id == request.id));
        self.saving.insert(request.id.clone());
        let rope = text.clone();
        background(
            move || {
                if backup.is_some_and(|b| b.write().is_err()) {
                    return Err(SaveError::NoBackup);
                }
                files::write(&header, &rope).map_err(|e| SaveError::File(Arc::new(e)))
            },
            move |result| Message::Saved(request.clone(), version, text.clone(), result),
        )
    }

    pub fn saved(
        &mut self,
        request: SaveRequest,
        version: u64,
        text: Rope,
        result: Result<FileInfo, SaveError>,
    ) -> Task<Message> {
        self.saving.remove(&request.id);
        let quit = std::mem::take(&mut self.quit_after_save);
        let Some(index) = self.index(&request.id) else {
            return Task::none();
        };
        let info = match result {
            Ok(info) => info,
            Err(e) => return self.save_failed(request, e),
        };
        let tab = &mut self.tabs[index];
        if tab.path.as_ref() != Some(&info.path) {
            tab.set_lang(lang::detect(&info.name));
        }
        // Cambiar el fin de línea mientras se guardaba sigue siendo un cambio pendiente.
        let eol = tab.eol;
        tab.eol_changed = eol != info.eol;
        tab.set_info(info);
        tab.eol = eol;
        if let Some(doc) = tab.doc_mut() {
            doc.buffer_mut().mark_saved(text, version);
        }
        self.layout_changed();

        let (key, dirty) = (self.tabs[index].key.clone(), self.tabs[index].is_dirty());
        let twin = self
            .tabs
            .iter()
            .find(|t| t.id != request.id && t.key == key && !t.is_dirty())
            .map(|t| t.id.clone());
        let mut tasks = Vec::new();
        if let Some(twin) = twin {
            tasks.push(self.remove(&twin));
        }
        if request.close && !dirty {
            tasks.push(self.remove(&request.id));
        }
        if quit {
            tasks.push(self.close_window());
        }
        Task::batch(tasks)
    }

    fn save_failed(&mut self, request: SaveRequest, error: SaveError) -> Task<Message> {
        let title = self
            .find_tab(&request.id)
            .map(|t| t.title.clone())
            .unwrap_or_default();
        let answer = |label: &str, danger, message| Answer {
            label: label.into(),
            danger,
            message,
        };
        let error = match error {
            SaveError::File(e) => e,
            SaveError::NoBackup => {
                let body = "No se pudo guardar el borrador; quizá el disco esté lleno. Si el guardado se interrumpe, el archivo podría quedar incompleto.";
                let anyway = Message::SaveAnyway(request);
                let actions = vec![answer("Guardar de todos modos", true, anyway)];
                return self.ask("No hay copia de respaldo".into(), body.into(), actions);
            }
        };
        match &*error {
            Error::Conflict => {
                let body = "Otro programa modificó el archivo desde que lo abriste. Si lo sobrescribes, se pierden esos cambios.";
                let overwrite = SaveRequest {
                    overwrite: true,
                    ..request.clone()
                };
                let actions = vec![
                    answer("Guardar como…", false, Message::SaveAs(request)),
                    answer("Sobrescribir", true, Message::Save(overwrite)),
                ];
                self.ask(format!("{title} cambió en disco"), body.into(), actions)
            }
            Error::Unencodable(_) => {
                let body = format!("{error}. Conviértelo a UTF-8 para conservar todo el texto.");
                let actions = vec![answer(
                    "Guardar en UTF-8",
                    false,
                    Message::SaveUtf8(request),
                )];
                self.ask("Este archivo necesita UTF-8".into(), body, actions)
            }
            _ => self.notify(format!("No se pudo guardar {title}: {error}"), true),
        }
    }

    pub fn save_utf8(&mut self, request: SaveRequest) -> Task<Message> {
        if let Some(tab) = self.find_tab(&request.id) {
            tab.encoding = Encoding::Utf8;
        }
        self.save(request)
    }

    pub fn picked(&mut self, request: SaveRequest, path: Option<PathBuf>) -> Task<Message> {
        self.focus_editor = true;
        match path {
            Some(path) => self.save(SaveRequest {
                path: Some(path),
                ..request
            }),
            None => Task::none(),
        }
    }

    /// Pregunta dónde guardar.
    pub fn pick(&mut self, request: SaveRequest) -> Task<Message> {
        self.modal = None;
        let Some(tab) = self.find_tab(&request.id).filter(|t| t.doc().is_some()) else {
            return Task::none();
        };
        let mut dialog = AsyncFileDialog::new().set_title("Guardar como");
        dialog = match tab.path.as_ref().map(Path::new) {
            Some(path) => {
                let name = path.file_name().unwrap_or_default().to_string_lossy();
                let dialog = dialog.set_file_name(name);
                match path.parent() {
                    Some(folder) => dialog.set_directory(folder),
                    None => dialog,
                }
            }
            None => dialog.set_file_name(format!("{}.{}", tab.title, tab.lang.extension())),
        };
        self.dialog(dialog, |d| {
            Box::pin(async { d.save_file().await.map(|f| f.path().to_owned()) })
        })
        .map(move |path| Message::Picked(request.clone(), path))
    }

    pub fn open_dialog(&mut self) -> Task<Message> {
        let dialog = AsyncFileDialog::new().set_title("Abrir archivos");
        self.dialog(dialog, |d| {
            Box::pin(async {
                let files = d.pick_files().await.unwrap_or_default();
                files.iter().map(|f| f.path().to_owned()).collect()
            })
        })
        .map(Message::Open)
    }

    /// Un diálogo del sistema, unido a la ventana para que la bloquee mientras tanto.
    fn dialog<T: Send + 'static>(
        &self,
        dialog: AsyncFileDialog,
        run: fn(AsyncFileDialog) -> Pin<Box<dyn Future<Output = T> + Send>>,
    ) -> Task<T> {
        match self.window {
            Some(id) => {
                window::run(id, move |parent| run(dialog.set_parent(&parent))).then(Task::future)
            }
            None => Task::future(run(dialog)),
        }
    }
}
