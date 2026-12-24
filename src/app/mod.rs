//! La aplicación: estado, mensajes y cómo cambia uno con el otro.
//!
//! Lo lento (leer, guardar, buscar en archivos grandes) va en otro hilo y vuelve como
//! mensaje. Sin mensajes no se calcula ni se dibuja nada.

mod files;
mod find;
mod session;
mod tab;
#[cfg(test)]
mod tests;
mod update;
mod view;

pub use files::SaveRequest;
pub use tab::{State, Tab, TabId};

use crate::{
    core::{
        autosave::Autosave,
        error::Error,
        files::{Eol, FileInfo},
        lang::Lang,
        session::{Session, SessionStore},
        settings::{Settings, Theme, DEFAULT_FONT, MAX_FONT, MIN_FONT},
    },
    editor::{Action, Document},
    ui::{commands::Command, reveal::reveal, theme},
};
use find::{Find, Query};
use iced::{
    advanced::widget::{
        operate,
        operation::focusable::{focus, unfocus},
        Id,
    },
    widget::operation::{focus_next, select_all},
    window, Size, Task,
};
use ropey::Rope;
use std::{
    collections::HashSet,
    ops::Range,
    path::PathBuf,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

pub const EDITOR: Id = Id::new("editor");
const FIND_INPUT: Id = Id::new("buscar");
const PALETTE_INPUT: Id = Id::new("paleta");
const PALETTE_LIST: Id = Id::new("paleta-lista");
const PALETTE_ITEM: Id = Id::new("paleta-elegido");
const DOCK_LIST: Id = Id::new("pestañas");
const DOCK_ITEM: Id = Id::new("pestaña-activa");

/// Los mensajes se copian: el error va compartido.
pub type Shared<T> = Result<T, Arc<Error>>;
type Read = Shared<(FileInfo, Rope)>;

#[derive(Debug, Clone)]
pub enum Message {
    Ignore,
    Command(Command),
    /// Lo mismo desde el panel de ajustes, que es un diálogo.
    Adjust(Command),
    Edit(Action),
    Activate(TabId),
    CloseTab(TabId),
    Discard(TabId),
    Retry(TabId),
    Hover(TabId, bool),
    Language(&'static Lang),

    Open(Vec<PathBuf>),
    Opened(Vec<(PathBuf, Read)>),
    Loaded(TabId, Shared<(Option<FileInfo>, Rope)>),
    Reload(TabId),
    Reloaded(TabId, Read),
    Formatted(TabId, u64, Result<Rope, (usize, usize)>),

    Save(SaveRequest),
    SaveAs(SaveRequest),
    SaveAnyway(SaveRequest),
    SaveUtf8(SaveRequest),
    Picked(SaveRequest, Option<PathBuf>),
    Saved(SaveRequest, u64, Rope, Result<FileInfo, files::SaveError>),

    Update(update::Event),

    Tick,
    SessionWritten(Shared<()>, session::Drafts),

    FindText(String),
    ReplaceText(String),
    FindCase,
    FindRegex,
    FindToggleReplace,
    FindGo(find::Go),
    FindSubmit,
    FindClose,
    Replace,
    ReplaceAll,
    Found(u64, Vec<Range<usize>>),

    PaletteText(String),
    PaletteHover(usize),
    PaletteRun(usize),
    PaletteSubmit,
    Nav(Nav),
    Escape,
    CloseModal,
    ToastExpired(u64),
    CloseToast,

    WindowReady(window::Id, f32),
    Rescaled(f32),
    Resized(Size),
    Unfocused,
    SystemTheme(iced::theme::Mode),
    Dragging(bool),
    /// Otra instancia pidió abrir archivos o solo traer la ventana al frente.
    Summoned(Vec<PathBuf>),
    CloseWindow,
    Quit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Nav {
    Back,
    Forward,
    Accept,
}

pub struct Choice {
    pub title: String,
    pub body: String,
    /// La primera es la principal. «Cancelar» se añade siempre, al final.
    pub actions: Vec<Answer>,
    /// Lo que activaría Intro.
    pub selected: usize,
}

pub struct Answer {
    pub label: String,
    pub danger: bool,
    pub message: Message,
}

pub enum Modal {
    Palette { text: String, index: usize },
    Settings,
    Choice(Choice),
}

pub struct Toast {
    pub text: String,
    pub error: bool,
    nonce: u64,
}

pub struct App {
    tabs: Vec<Tab>,
    active: TabId,
    settings: Settings,
    settings_path: Option<PathBuf>,

    /// `None` si no se pudo leer la sesión: no se escribe encima de ella.
    store: Option<Arc<Mutex<SessionStore>>>,
    /// Lo que había en `session.json` y esta versión no usa.
    template: Session,
    autosave: Autosave,
    timer: bool,
    writing: bool,
    session_failed: bool,
    accepted_no_backup: bool,
    saving: HashSet<TabId>,
    quit_after_save: bool,

    query: Query,
    find: Option<Find>,
    modal: Option<Modal>,
    toast: Option<Toast>,
    nonce: u64,
    updates: update::Updates,
    hovered: Option<TabId>,
    dragging: bool,

    window: Option<window::Id>,
    size: Size,
    scale: f32,
    system_dark: bool,
    focus_editor: bool,
}

/// Espera sin gastar CPU: el hilo duerme y muere al terminar.
fn after(wait: Duration, message: Message) -> Task<Message> {
    let (done, waiting) = iced::futures::channel::oneshot::channel();
    let spawned = std::thread::Builder::new()
        .stack_size(64 * 1024)
        .spawn(move || {
            std::thread::sleep(wait);
            let _ = done.send(());
        });
    match spawned {
        Ok(_) => Task::perform(waiting, move |_| message.clone()),
        Err(_) => Task::done(message),
    }
}

/// Trabajo que bloquea, fuera del hilo de la ventana.
fn background<T: Send + 'static>(
    job: impl FnOnce() -> T + Send + 'static,
    done: impl Fn(T) -> Message + Send + 'static,
) -> Task<Message> {
    Task::perform(async move { job() }, done)
}

impl App {
    /// `data` es la carpeta de la sesión y `files` lo que pidió abrir el sistema.
    pub fn new(data: Option<PathBuf>, files: Vec<PathBuf>) -> (Self, Task<Message>) {
        let settings_path = data.as_ref().map(|d| d.join("settings.json"));
        let settings = settings_path
            .as_ref()
            .map_or_else(Settings::default, |p| Settings::load(p));
        let restored = session::restore(data);
        let mut app = Self {
            tabs: restored.tabs,
            active: restored.active,
            settings,
            settings_path,
            store: restored.store,
            template: restored.template,
            autosave: Autosave::default(),
            timer: false,
            writing: false,
            session_failed: false,
            accepted_no_backup: false,
            saving: HashSet::new(),
            quit_after_save: false,
            query: Query::default(),
            find: None,
            modal: None,
            toast: None,
            nonce: 0,
            updates: update::Updates::default(),
            hovered: None,
            dragging: false,
            window: None,
            size: Size::new(1180.0, 760.0),
            scale: 1.0,
            system_dark: false,
            focus_editor: true,
        };
        let mut tasks = Vec::new();
        if let Some(error) = restored.error {
            let text = format!("No se pudo leer la sesión; no se guardarán borradores: {error}");
            tasks.push(app.notify(text, true));
        }
        if !files.is_empty() {
            tasks.push(app.open(files));
        }
        tasks.push(app.check_on_startup());
        tasks.push(app.settle());
        (app, Task::batch(tasks))
    }

    pub fn title(&self) -> String {
        let tab = self.tab();
        let mark = if tab.is_dirty() { "• " } else { "" };
        format!("{mark}{} — Lume Pad", tab.title)
    }

    pub fn is_dark(&self) -> bool {
        match self.settings.theme {
            Theme::System => self.system_dark,
            theme => theme == Theme::Dark,
        }
    }

    fn colors(&self) -> &'static theme::Colors {
        match self.is_dark() {
            true => &theme::DARK,
            false => &theme::LIGHT,
        }
    }

    fn index(&self, id: &str) -> Option<usize> {
        self.tabs.iter().position(|t| t.id == id)
    }

    fn tab(&self) -> &Tab {
        &self.tabs[self.index(&self.active).unwrap_or(0)]
    }

    fn tab_mut(&mut self) -> &mut Tab {
        let index = self.index(&self.active).unwrap_or(0);
        &mut self.tabs[index]
    }

    fn find_tab(&mut self, id: &str) -> Option<&mut Tab> {
        self.tabs.iter_mut().find(|t| t.id == id)
    }

    fn doc(&self) -> Option<&Document> {
        self.tab().doc()
    }

    fn doc_mut(&mut self) -> Option<&mut Document> {
        self.tab_mut().doc_mut()
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        let task = self.handle(message);
        Task::batch([task, self.settle()])
    }

    /// Lo que debe cumplirse tras cualquier cambio.
    fn settle(&mut self) -> Task<Message> {
        let mut tasks = Vec::new();
        let (settings, scale, text) = (self.settings.clone(), self.scale, self.colors().text);
        let active = self.active.clone();
        for tab in &mut self.tabs {
            if tab.id == active {
                let (wrap, numbers) = (tab.wraps(&settings), tab.numbered(&settings));
                let lang = tab.lang;
                if let Some(doc) = tab.doc_mut() {
                    doc.set_lang(lang);
                    doc.set_palette(text);
                    doc.set_scale(scale);
                    doc.set_font_size(settings.font_size.into());
                    doc.set_numbers(numbers);
                    doc.set_wrap(wrap);
                }
            } else if let Some(doc) = tab.doc_mut() {
                doc.rest();
            }
        }
        // El texto se lee la primera vez que se muestra la pestaña.
        if matches!(self.tab().state, State::Idle) {
            tasks.push(self.load(active));
        }
        if self.focus_editor && self.modal.is_none() && self.doc().is_some() {
            self.focus_editor = false;
            tasks.push(operate(focus(EDITOR)));
        }
        if let (Some(due), false, false) = (self.autosave.due(), self.timer, self.writing) {
            self.timer = true;
            tasks.push(after(
                due.saturating_duration_since(Instant::now()),
                Message::Tick,
            ));
        }
        Task::batch(tasks)
    }

    fn handle(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Ignore => {}
            // Con un diálogo abierto los atajos no actúan sobre lo que hay detrás.
            Message::Command(_) if self.modal.is_some() => {}
            Message::Command(command) | Message::Adjust(command) => return self.command(command),
            Message::Edit(action) => return self.edit(action),
            Message::Activate(id) => return self.activate(id),
            Message::CloseTab(id) => return self.close_tab(id),
            Message::Discard(id) => {
                self.modal = None;
                return self.remove(&id);
            }
            Message::Retry(id) => return self.load(id),
            Message::Hover(id, over) => {
                if over {
                    self.hovered = Some(id);
                } else if self.hovered.as_ref() == Some(&id) {
                    self.hovered = None;
                }
            }
            Message::Language(lang) => {
                self.tab_mut().set_lang(lang);
                self.focus_editor = true;
                self.layout_changed();
            }

            Message::Open(paths) => return self.open(paths),
            Message::Opened(files) => return self.opened(files),
            Message::Loaded(id, result) => return self.loaded(&id, result),
            Message::Reload(id) => return self.reload(id),
            Message::Reloaded(id, result) => return self.reloaded(&id, result),
            Message::Formatted(id, version, result) => return self.formatted(&id, version, result),

            Message::Save(request) => return self.save(request),
            Message::SaveAs(request) => return self.pick(request),
            Message::SaveAnyway(request) => {
                self.accepted_no_backup = true;
                return self.save(request);
            }
            Message::SaveUtf8(request) => return self.save_utf8(request),
            Message::Picked(request, path) => return self.picked(request, path),
            Message::Saved(request, version, text, result) => {
                return self.saved(request, version, text, result)
            }

            Message::Update(event) => return self.update_event(event),

            Message::Tick => {
                self.timer = false;
                return self.write_session(false);
            }
            Message::SessionWritten(result, drafts) => return self.session_written(result, drafts),

            Message::FindText(text) => {
                self.query.search = text;
                return self.search();
            }
            Message::ReplaceText(text) => self.query.replace = text,
            Message::FindCase => {
                self.query.case_sensitive ^= true;
                return self.search();
            }
            Message::FindRegex => {
                self.query.regexp ^= true;
                return self.search();
            }
            Message::FindToggleReplace => {
                let replace = self.find.as_ref().is_some_and(|f| !f.replace);
                return self.open_find(replace);
            }
            Message::FindGo(go) => self.find_go(go),
            Message::FindSubmit => {
                let back = shift_is_down();
                self.find_go(if back {
                    find::Go::Previous
                } else {
                    find::Go::Next
                });
            }
            Message::FindClose => self.close_find(),
            Message::Replace => return self.replace_next(),
            Message::ReplaceAll => return self.replace_all(),
            Message::Found(ticket, matches) => self.found(ticket, matches),

            Message::PaletteText(value) => {
                self.modal = Some(Modal::Palette {
                    text: value,
                    index: 0,
                })
            }
            Message::PaletteHover(at) => {
                if let Some(Modal::Palette { index, .. }) = &mut self.modal {
                    *index = at;
                }
            }
            Message::PaletteRun(at) => return self.run_palette(at),
            Message::PaletteSubmit => {
                if let Some(Modal::Palette { index, .. }) = self.modal {
                    return self.run_palette(index);
                }
            }
            Message::Nav(nav) => return self.navigate(nav),
            Message::Escape => match (&self.modal, &self.find) {
                (Some(_), _) => self.close_modal(),
                (None, Some(_)) => self.close_find(),
                _ => {}
            },
            Message::CloseModal => self.close_modal(),
            Message::ToastExpired(nonce) => {
                if self.toast.as_ref().is_some_and(|t| t.nonce == nonce) {
                    self.toast = None;
                }
            }
            Message::CloseToast => {
                self.toast = None;
                self.focus_editor = true;
            }

            Message::WindowReady(id, scale) => {
                self.window = Some(id);
                self.scale = scale;
            }
            Message::Rescaled(scale) => self.scale = scale,
            Message::Resized(size) => self.size = size,
            // Cubre los cierres que no avisan, como apagar el equipo. Si no hay cambios
            // pendientes no escribe nada.
            Message::Unfocused => return self.write_session(true),
            Message::SystemTheme(mode) => self.system_dark = mode == iced::theme::Mode::Dark,
            Message::Dragging(over) => self.dragging = over,
            Message::Summoned(files) => {
                let front = match self.window {
                    Some(id) => Task::batch([window::minimize(id, false), window::gain_focus(id)]),
                    None => Task::none(),
                };
                return Task::batch([front, self.open(files)]);
            }
            Message::CloseWindow => return self.close_window(),
            Message::Quit => return iced::exit(),
        }
        Task::none()
    }

    fn command(&mut self, command: Command) -> Task<Message> {
        self.focus_editor = !matches!(command, Command::Find | Command::Replace);
        let id = self.active.clone();
        match command {
            Command::New => {
                let tab = Tab::untitled(&self.tabs);
                let id = tab.id.clone();
                self.tabs.push(tab);
                self.layout_changed();
                return self.activate(id);
            }
            Command::Open => return self.open_dialog(),
            Command::Save => return self.save(SaveRequest::new(id)),
            Command::SaveAs => return self.pick(SaveRequest::new(id)),
            Command::Close => return self.close_tab(id),
            Command::FormatJson => return self.format_json(),
            Command::Find => return self.open_find(false),
            Command::Replace => return self.open_find(true),
            Command::Wrap => {
                let wrap = !self.tab().wraps(&self.settings);
                self.tab_mut().wrap = Some(wrap);
                self.layout_changed();
            }
            Command::Eol => self.toggle_eol(),
            Command::Reload => return self.ask_reload(id),
            Command::Next => return self.cycle(1),
            Command::Previous => return self.cycle(self.tabs.len() - 1),
            Command::Theme(theme) => self.configure(|s| s.theme = theme),
            Command::Dock(dock) => {
                self.configure(|s| s.dock = dock);
                return reveal(DOCK_LIST, DOCK_ITEM);
            }
            Command::Numbers => self.configure(|s| s.text_line_numbers ^= true),
            Command::WrapText => self.configure(|s| s.wrap_text ^= true),
            Command::WrapCode => self.configure(|s| s.wrap_code ^= true),
            Command::ZoomIn => self.configure(|s| s.font_size = (s.font_size + 1).min(MAX_FONT)),
            Command::ZoomOut => self.configure(|s| s.font_size = (s.font_size - 1).max(MIN_FONT)),
            Command::ZoomReset => self.configure(|s| s.font_size = DEFAULT_FONT),
            Command::CheckUpdates => {
                return self.update_event(update::Event::Check { silent: false })
            }
            Command::UpdatesOnStartup => self.configure(|s| s.check_updates ^= true),
            Command::Settings => return self.show(Modal::Settings),
            Command::Palette => {
                let text = String::new();
                let open = self.show(Modal::Palette { text, index: 0 });
                return Task::batch([open, operate(focus(PALETTE_INPUT))]);
            }
        }
        Task::none()
    }

    fn configure(&mut self, change: impl FnOnce(&mut Settings)) {
        let before = self.settings.clone();
        change(&mut self.settings);
        if self.settings == before {
            return;
        }
        let saved = self.settings_path.as_ref().map(|p| self.settings.save(p));
        if let Some(Err(e)) = saved {
            self.toast =
                Some(self.new_toast(format!("No se pudieron guardar los ajustes: {e}"), true));
        }
    }

    fn edit(&mut self, action: Action) -> Task<Message> {
        let Some(doc) = self.doc_mut() else {
            return Task::none();
        };
        if doc.perform(action) {
            return self.text_changed();
        }
        Task::none()
    }

    /// El texto de la pestaña activa es otro.
    fn text_changed(&mut self) -> Task<Message> {
        self.draft_changed();
        self.search()
    }

    fn toggle_eol(&mut self) {
        let tab = self.tab_mut();
        if tab.doc().is_none() {
            return;
        }
        tab.eol = match tab.eol {
            Eol::Lf => Eol::Crlf,
            Eol::Crlf => Eol::Lf,
        };
        tab.eol_changed = tab.path.is_some();
        self.draft_changed();
    }

    fn activate(&mut self, id: TabId) -> Task<Message> {
        self.focus_editor = true;
        if self.index(&id).is_none() {
            return Task::none();
        }
        if self.active != id {
            self.keep_cursor();
            if let Some(doc) = self.doc_mut() {
                doc.set_matches(Vec::new());
            }
            self.active = id;
        }
        Task::batch([self.search(), reveal(DOCK_LIST, DOCK_ITEM)])
    }

    fn cycle(&mut self, step: usize) -> Task<Message> {
        let index = self.index(&self.active).unwrap_or(0);
        let next = (index + step) % self.tabs.len();
        self.activate(self.tabs[next].id.clone())
    }

    fn close_tab(&mut self, id: TabId) -> Task<Message> {
        let Some(index) = self.index(&id) else {
            return Task::none();
        };
        if !self.tabs[index].is_dirty() {
            return self.remove(&id);
        }
        let shown = self.activate(id.clone());
        let save = SaveRequest::closing(id.clone());
        let choice = Choice {
            title: format!("¿Guardar {}?", self.tabs[index].title),
            body: "Al cerrar la pestaña se descarta su borrador.".into(),
            actions: vec![
                Answer {
                    label: "Guardar".into(),
                    danger: false,
                    message: Message::Save(save),
                },
                Answer {
                    label: "No guardar".into(),
                    danger: true,
                    message: Message::Discard(id),
                },
            ],
            selected: 0,
        };
        Task::batch([shown, self.show(Modal::Choice(choice))])
    }

    fn remove(&mut self, id: &str) -> Task<Message> {
        let Some(index) = self.index(id) else {
            return Task::none();
        };
        self.tabs.remove(index);
        self.focus_editor = true;
        self.layout_changed();
        if self.tabs.is_empty() {
            self.tabs.push(Tab::untitled(&[]));
        }
        if self.active != id {
            return Task::none();
        }
        let next = index.min(self.tabs.len() - 1);
        self.active = self.tabs[next].id.clone();
        Task::batch([self.search(), reveal(DOCK_LIST, DOCK_ITEM)])
    }

    fn show(&mut self, modal: Modal) -> Task<Message> {
        self.modal = Some(modal);
        // El editor no debe recibir lo que se teclee con el diálogo abierto.
        operate(unfocus())
    }

    fn ask(&mut self, title: String, body: String, actions: Vec<Answer>) -> Task<Message> {
        // Si lo principal pierde datos, Intro no debe hacerlo sin querer.
        let selected = match actions.first().is_some_and(|a| a.danger) {
            true => actions.len(),
            false => 0,
        };
        self.show(Modal::Choice(Choice {
            title,
            body,
            actions,
            selected,
        }))
    }

    fn close_modal(&mut self) {
        self.modal = None;
        self.quit_after_save = false;
        self.focus_editor = true;
    }

    fn navigate(&mut self, nav: Nav) -> Task<Message> {
        let count = self.palette_items().len();
        match &mut self.modal {
            Some(Modal::Choice(choice)) => {
                let total = choice.actions.len() + 1;
                match nav {
                    Nav::Back => choice.selected = (choice.selected + total - 1) % total,
                    Nav::Forward => choice.selected = (choice.selected + 1) % total,
                    Nav::Accept => {
                        return Task::done(match choice.actions.get(choice.selected) {
                            Some(answer) => answer.message.clone(),
                            None => Message::CloseModal,
                        })
                    }
                }
            }
            Some(Modal::Palette { index, .. }) if count > 0 => {
                match nav {
                    Nav::Back => *index = (*index + count - 1) % count,
                    Nav::Forward => *index = (*index + 1) % count,
                    Nav::Accept => return Task::none(),
                }
                return reveal(PALETTE_LIST, PALETTE_ITEM);
            }
            None if self.find.as_ref().is_some_and(|f| f.replace) && nav == Nav::Forward => {
                return focus_next();
            }
            _ => {}
        }
        Task::none()
    }

    fn run_palette(&mut self, at: usize) -> Task<Message> {
        let Some(item) = self.palette_items().into_iter().nth(at) else {
            return Task::none();
        };
        self.close_modal();
        self.handle(item.message)
    }

    fn new_toast(&mut self, text: String, error: bool) -> Toast {
        self.nonce += 1;
        Toast {
            text,
            error,
            nonce: self.nonce,
        }
    }

    fn notify(&mut self, text: impl Into<String>, error: bool) -> Task<Message> {
        let toast = self.new_toast(text.into(), error);
        let expired = Message::ToastExpired(toast.nonce);
        self.toast = Some(toast);
        after(Duration::from_secs(if error { 9 } else { 4 }), expired)
    }

    fn open_find(&mut self, replace: bool) -> Task<Message> {
        let selected = self.doc().map(|d| d.buffer().selected());
        if let Some(text) = selected.filter(|s| s.len_chars() > 0 && s.len_chars() <= 200) {
            if text.len_lines() == 1 {
                self.query.search = text.to_string();
            }
        }
        self.find.get_or_insert_default().replace = replace;
        self.focus_editor = false;
        let search = self.search();
        Task::batch([search, operate(focus(FIND_INPUT)), select_all(FIND_INPUT)])
    }

    fn close_find(&mut self) {
        self.find = None;
        self.focus_editor = true;
        if let Some(doc) = self.doc_mut() {
            doc.set_matches(Vec::new());
        }
    }
}

/// Estado de Mayús, para distinguir Intro de Mayús+Intro en los campos de texto.
static SHIFT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn shift_is_down() -> bool {
    SHIFT.load(std::sync::atomic::Ordering::Relaxed)
}

pub mod events {
    //! Lo que llega de la ventana. Todo lo demás se descarta sin despertar a la app.

    use super::{Message, Nav, SHIFT};
    use crate::ui::commands::{shortcut, Command};
    use iced::{
        event::{self, Status},
        keyboard::{self, key::Named, Key},
        window, Event,
    };
    use std::sync::atomic::Ordering;

    pub fn listen() -> iced::Subscription<Message> {
        event::listen_with(translate)
    }

    fn translate(event: Event, status: Status, _: window::Id) -> Option<Message> {
        match event {
            Event::Keyboard(keyboard::Event::ModifiersChanged(m)) => {
                SHIFT.store(m.shift(), Ordering::Relaxed);
                None
            }
            Event::Keyboard(keyboard::Event::KeyPressed {
                key,
                physical_key,
                modifiers,
                repeat,
                ..
            }) => {
                if let Some(command) = shortcut(&key, physical_key, modifiers) {
                    let repeats = matches!(
                        command,
                        Command::Next | Command::Previous | Command::ZoomIn | Command::ZoomOut
                    );
                    return (!repeat || repeats).then_some(Message::Command(command));
                }
                let free = status == Status::Ignored && !modifiers.command() && !modifiers.alt();
                match key {
                    Key::Named(Named::Escape) => Some(Message::Escape),
                    Key::Named(named) if free => Some(Message::Nav(match named {
                        Named::Tab if modifiers.shift() => Nav::Back,
                        Named::Tab | Named::ArrowDown | Named::ArrowRight => Nav::Forward,
                        Named::ArrowUp | Named::ArrowLeft => Nav::Back,
                        Named::Enter if !repeat => Nav::Accept,
                        _ => return None,
                    })),
                    _ => None,
                }
            }
            Event::Window(event) => match event {
                window::Event::Rescaled(scale) => Some(Message::Rescaled(scale)),
                window::Event::Resized(size) => Some(Message::Resized(size)),
                window::Event::Unfocused => Some(Message::Unfocused),
                window::Event::CloseRequested => Some(Message::CloseWindow),
                window::Event::FileHovered(_) => Some(Message::Dragging(true)),
                window::Event::FilesHoveredLeft => Some(Message::Dragging(false)),
                window::Event::FileDropped(path) => Some(Message::Open(vec![path])),
                _ => None,
            },
            _ => None,
        }
    }
}
