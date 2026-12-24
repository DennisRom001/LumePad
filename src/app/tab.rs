use crate::{
    core::{
        files::FileInfo,
        lang::{self, Family, Lang},
        session::{untitled_name, SavedTab},
        settings::Settings,
    },
    editor::{Document, LARGE_FILE},
};
use std::{
    ops::{Deref, DerefMut},
    sync::atomic::{AtomicU32, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

pub type TabId = String;

pub enum State {
    /// Aún no se ha mostrado: su texto sigue en el disco.
    Idle,
    Loading,
    Ready(Box<Document>),
    Failed(String),
}

/// Lo que se guarda en la sesión más el texto abierto.
pub struct Tab {
    saved: SavedTab,
    pub lang: &'static Lang,
    pub state: State,
    /// Cambiar el fin de línea obliga a guardar aunque el texto sea el mismo.
    pub eol_changed: bool,
}

impl Deref for Tab {
    type Target = SavedTab;

    fn deref(&self) -> &SavedTab {
        &self.saved
    }
}

impl DerefMut for Tab {
    fn deref_mut(&mut self) -> &mut SavedTab {
        &mut self.saved
    }
}

/// Único en este equipo; solo letras, números y guiones, porque da nombre al borrador.
fn new_id() -> TabId {
    static COUNT: AtomicU32 = AtomicU32::new(0);
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    let count = COUNT.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    format!("{:x}-{pid:x}-{count:x}", now.unwrap_or_default().as_nanos())
}

impl Tab {
    pub fn restore(saved: SavedTab) -> Self {
        Self {
            lang: lang::by_id(&saved.lang),
            saved,
            state: State::Idle,
            eol_changed: false,
        }
    }

    pub fn untitled(others: &[Tab]) -> Self {
        Self::restore(SavedTab {
            id: new_id(),
            title: untitled_name(others.iter().map(|t| t.title.as_str())),
            ..SavedTab::default()
        })
    }

    pub fn file(info: FileInfo) -> Self {
        let mut tab = Self::untitled(&[]);
        tab.set_lang(lang::detect(&info.name));
        tab.set_info(info);
        tab
    }

    pub fn set_info(&mut self, info: FileInfo) {
        // Un nombre con controles bidireccionales podría aparentar otra extensión.
        self.title = info.name.replace(
            |c| matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{200e}' | '\u{200f}' | '\u{61c}'),
            "\u{fffd}",
        );
        self.path = Some(info.path);
        self.key = Some(info.key);
        self.encoding = info.encoding;
        self.eol = info.eol;
        self.stamp = Some(info.stamp);
        self.mixed_eol = info.mixed_eol;
        self.size = info.size;
    }

    pub fn set_lang(&mut self, lang: &'static Lang) {
        self.lang = lang;
        self.saved.lang = lang.id.into();
    }

    pub fn doc(&self) -> Option<&Document> {
        match &self.state {
            State::Ready(doc) => Some(doc),
            _ => None,
        }
    }

    pub fn doc_mut(&mut self) -> Option<&mut Document> {
        match &mut self.state {
            State::Ready(doc) => Some(doc),
            _ => None,
        }
    }

    /// Hay cambios que solo están en el borrador.
    pub fn is_dirty(&self) -> bool {
        match &self.state {
            State::Ready(doc) => doc.buffer().is_modified() || self.eol_changed,
            _ => self.saved.dirty,
        }
    }

    /// Pestaña nueva sin usar.
    pub fn is_blank(&self) -> bool {
        self.path.is_none() && !self.is_dirty()
    }

    pub fn wraps(&self, settings: &Settings) -> bool {
        let size = self
            .doc()
            .map_or(self.size as usize, |d| d.buffer().rope().len_bytes());
        self.wrap.unwrap_or(match self.lang.family {
            _ if size > LARGE_FILE => false,
            Family::Text => settings.wrap_text,
            _ => settings.wrap_code,
        })
    }

    pub fn numbered(&self, settings: &Settings) -> bool {
        self.lang.family != Family::Text || settings.text_line_numbers
    }

    /// Lo que va a `session.json`.
    pub fn snapshot(&self) -> SavedTab {
        let mut saved = self.saved.clone();
        saved.dirty = self.is_dirty();
        if let Some(doc) = self.doc() {
            saved.cursor = doc.buffer().cursor_utf16();
        }
        saved
    }
}
