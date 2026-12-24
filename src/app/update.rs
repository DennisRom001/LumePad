//! Buscar e instalar versiones nuevas, siempre a petición salvo la consulta al abrir.

use super::{after, background, App, Message, Modal, Tab};
use crate::platform::update::{self, Update};
use iced::Task;
use std::{sync::Arc, time::Duration};

#[derive(Default)]
pub enum Phase {
    #[default]
    Idle,
    Checking,
    Latest,
    /// `None` mientras el servidor no informe del tamaño.
    Downloading(Option<u8>),
    Installing,
    Failed(String),
}

#[derive(Default)]
pub struct Updates {
    pub phase: Phase,
    /// Se conserva tras un fallo al instalar para poder reintentar.
    pub found: Option<Box<Update>>,
}

impl Updates {
    pub fn busy(&self) -> bool {
        matches!(
            self.phase,
            Phase::Checking | Phase::Downloading(_) | Phase::Installing
        )
    }
}

#[derive(Debug, Clone)]
pub enum Event {
    /// `silent`: la consulta al abrir no molesta si falla o no hay nada nuevo.
    Check {
        silent: bool,
    },
    Checked {
        silent: bool,
        result: Result<Option<Box<Update>>, String>,
    },
    Install,
    Progress(u8),
    Downloaded(Result<Arc<Vec<u8>>, String>),
    Installed(Result<(), String>),
}

impl App {
    /// Un poco después de abrir, para no competir con la lectura de los archivos.
    pub fn check_on_startup(&self) -> Task<Message> {
        match self.settings.check_updates && update::supported() {
            true => after(
                Duration::from_secs(3),
                Message::Update(Event::Check { silent: true }),
            ),
            false => Task::none(),
        }
    }

    pub fn update_event(&mut self, event: Event) -> Task<Message> {
        match event {
            Event::Check { silent } => {
                if self.updates.busy() {
                    return Task::none();
                }
                if !silent && self.modal.is_none() {
                    self.modal = Some(Modal::Settings);
                }
                self.updates.phase = Phase::Checking;
                return background(update::check, move |result| {
                    let result = result.map(|u| u.map(Box::new));
                    Message::Update(Event::Checked { silent, result })
                });
            }
            Event::Checked { silent, result } => {
                self.updates.phase = match result {
                    Ok(Some(found)) => {
                        self.updates.found = Some(found);
                        Phase::Idle
                    }
                    _ if silent => Phase::Idle,
                    Ok(None) => Phase::Latest,
                    Err(error) => Phase::Failed(error),
                };
            }
            Event::Install => return self.download_update(),
            Event::Progress(percent) => self.updates.phase = Phase::Downloading(Some(percent)),
            Event::Downloaded(Err(error)) | Event::Installed(Err(error)) => {
                self.updates.phase = Phase::Failed(error);
            }
            Event::Downloaded(Ok(bytes)) => return self.install_update(bytes),
            Event::Installed(Ok(())) => {
                update::relaunch();
                return self.close_window();
            }
        }
        Task::none()
    }

    fn download_update(&mut self) -> Task<Message> {
        let Some(found) = self.updates.found.clone().filter(|_| !self.updates.busy()) else {
            return Task::none();
        };
        self.updates.phase = Phase::Downloading(None);
        let (send, events) = iced::futures::channel::mpsc::unbounded();
        let spawned = std::thread::Builder::new().spawn(move || {
            let progress = |percent| drop(send.unbounded_send(Event::Progress(percent)));
            let bytes = update::download(&found, progress).map(Arc::new);
            let _ = send.unbounded_send(Event::Downloaded(bytes));
        });
        match spawned {
            Ok(_) => Task::run(events, Message::Update),
            Err(e) => Task::done(Message::Update(Event::Downloaded(Err(e.to_string())))),
        }
    }

    fn install_update(&mut self, bytes: Arc<Vec<u8>>) -> Task<Message> {
        let Some(found) = self.updates.found.clone() else {
            return Task::none();
        };
        self.updates.phase = Phase::Installing;
        // La app se cierra para instalar: un guardado a medias termina antes.
        if !self.saving.is_empty() {
            let retry = Message::Update(Event::Downloaded(Ok(bytes)));
            return after(Duration::from_millis(300), retry);
        }
        if self.snapshot(|_| true).write().is_err() && self.tabs.iter().any(Tab::is_dirty) {
            let text =
                "No se pudieron guardar los borradores. Guarda tus archivos antes de actualizar.";
            self.updates.phase = Phase::Failed(text.into());
            return Task::none();
        }
        let bytes = Arc::unwrap_or_clone(bytes);
        if cfg!(windows) {
            // Aquí mismo: nada se puede escribir entre el borrador guardado y el cierre.
            let result = update::install(&found, bytes);
            return self.update_event(Event::Installed(result));
        }
        background(
            move || update::install(&found, bytes),
            |result| Message::Update(Event::Installed(result)),
        )
    }

    /// Texto bajo la versión y si es un error.
    pub fn update_status(&self) -> (String, bool) {
        let text = match (&self.updates.phase, &self.updates.found) {
            (Phase::Failed(error), _) => return (error.clone(), true),
            (Phase::Checking, _) => "Buscando actualizaciones…".into(),
            (Phase::Downloading(None), _) => "Descargando…".into(),
            (Phase::Downloading(Some(percent)), _) => format!("Descargando… {percent} %"),
            (Phase::Installing, _) => "Instalando…".into(),
            (_, Some(found)) => format!("Nueva versión disponible: v{}", found.version),
            (Phase::Latest, None) => "Estás en la última versión".into(),
            (Phase::Idle, None) => String::new(),
        };
        (text, false)
    }
}
