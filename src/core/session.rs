//! Sesión persistente: `session.json` con las pestañas y un archivo por borrador.
//! El formato es el de la v0.1.0: ambas versiones pueden leer lo que escribe la otra.

use crate::core::{
    error::{Error, Result},
    files::{Encoding, Eol},
};
use ropey::Rope;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::{
    collections::{HashMap, HashSet},
    fs,
    io::{BufWriter, Write},
    path::{Path, PathBuf},
};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SavedTab {
    pub id: String,
    pub title: String,
    pub path: Option<String>,
    pub key: Option<String>,
    pub lang: String,
    pub encoding: Encoding,
    pub eol: Eol,
    pub stamp: Option<String>,
    pub mixed_eol: bool,
    pub size: u64,
    /// `None`: usa la preferencia según el tipo de archivo.
    pub wrap: Option<bool>,
    pub dirty: bool,
    /// En unidades UTF-16 con saltos `\n`, como lo guardaba la v0.1.0.
    pub cursor: usize,
    /// Campos de otras versiones: se conservan tal cual.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl Default for SavedTab {
    fn default() -> Self {
        Self {
            id: String::new(),
            title: "Sin título 1".into(),
            path: None,
            key: None,
            lang: "text".into(),
            encoding: Encoding::Utf8,
            eol: if cfg!(windows) { Eol::Crlf } else { Eol::Lf },
            stamp: None,
            mixed_eol: false,
            size: 0,
            wrap: None,
            dirty: false,
            cursor: 0,
            extra: Map::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Session {
    pub version: u32,
    pub tabs: Vec<SavedTab>,
    /// Pestaña activa. La v0.1.0 la llamaba así por la vista dividida.
    #[serde(rename = "left")]
    pub active: Option<String>,
    right: Option<String>,
    split: bool,
    focused: &'static str,
    #[serde(flatten)]
    extra: Map<String, Value>,
}

impl Session {
    pub fn new(tabs: Vec<SavedTab>, active: Option<String>) -> Self {
        Self {
            version: 1,
            tabs,
            active,
            right: None,
            split: false,
            focused: "left",
            extra: Map::new(),
        }
    }

    /// Convierte lo leído en un estado válido aunque falten datos o haya referencias rotas.
    fn from_value(mut root: Map<String, Value>) -> Self {
        let text = |v: Option<Value>| v.and_then(|v| v.as_str().map(str::to_owned));
        let mut tabs = Vec::new();
        if let Some(Value::Array(items)) = root.remove("tabs") {
            for item in items {
                let id = item["id"].as_str().filter(|id| valid_id(id));
                let Some(id) = id.map(str::to_owned) else {
                    continue;
                };
                // Un dato irreconocible no debe costar la pestaña ni su borrador.
                tabs.push(serde_json::from_value(item).unwrap_or_else(|_| recovered(&tabs, id)));
            }
        }
        let left = text(root.remove("left"));
        let right = text(root.remove("right"));
        let on_right = root.remove("split") == Some(Value::Bool(true))
            && text(root.remove("focused")).as_deref() == Some("right");
        root.remove("focused");
        root.remove("version");
        let wanted = if on_right { right } else { left };
        let active = wanted
            .filter(|id| tabs.iter().any(|t| t.id == *id))
            .or_else(|| tabs.first().map(|t| t.id.clone()));
        let mut session = Self::new(tabs, active);
        session.extra = root;
        session
    }

    fn keep(&self) -> HashSet<&str> {
        self.tabs
            .iter()
            .filter(|t| t.dirty)
            .map(|t| t.id.as_str())
            .collect()
    }
}

/// «Sin título N» con el primer número libre.
pub fn untitled_name<'a>(titles: impl Iterator<Item = &'a str>) -> String {
    let used: HashSet<&str> = titles.collect();
    (1..)
        .map(|n| format!("Sin título {n}"))
        .find(|t| !used.contains(t.as_str()))
        .unwrap_or_default()
}

fn recovered(tabs: &[SavedTab], id: String) -> SavedTab {
    SavedTab {
        title: untitled_name(tabs.iter().map(|t| t.title.as_str())),
        id,
        dirty: true,
        ..SavedTab::default()
    }
}

fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 64 && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

pub(crate) fn write_atomic<'a>(path: &Path, chunks: impl Iterator<Item = &'a [u8]>) -> Result<()> {
    let dir = path
        .parent()
        .ok_or_else(|| Error::Invalid("ruta sin carpeta".into()))?;
    let mut tmp = BufWriter::new(tempfile::NamedTempFile::new_in(dir)?);
    for chunk in chunks {
        tmp.write_all(chunk)?;
    }
    let tmp = tmp.into_inner().map_err(|e| Error::from(e.into_error()))?;
    tmp.as_file().sync_all()?;
    tmp.persist(path).map_err(|e| Error::from(e.error))?;
    Ok(())
}

pub struct SessionStore {
    root: PathBuf,
    /// Lo que hay en disco: si lo nuevo es igual, no se escribe.
    index: Option<Value>,
    drafts: HashMap<String, Rope>,
}

impl SessionStore {
    pub fn new(root: PathBuf) -> Result<Self> {
        fs::create_dir_all(root.join("drafts"))?;
        Ok(Self {
            root,
            index: None,
            drafts: HashMap::new(),
        })
    }

    fn index_path(&self) -> PathBuf {
        self.root.join("session.json")
    }

    fn draft_path(&self, id: &str) -> Result<PathBuf> {
        if !valid_id(id) {
            return Err(Error::Invalid("identificador de borrador".into()));
        }
        Ok(self.root.join("drafts").join(format!("{id}.txt")))
    }

    fn draft_ids(&self) -> Result<Vec<String>> {
        Ok(fs::read_dir(self.root.join("drafts"))?
            .flatten()
            .filter_map(|e| {
                e.file_name()
                    .to_str()?
                    .strip_suffix(".txt")
                    .map(str::to_owned)
            })
            // Un archivo ajeno en la carpeta no debe impedir guardar la sesión.
            .filter(|id| valid_id(id))
            .collect())
    }

    /// La sesión guardada; si el índice se dañó, una con los borradores que queden.
    /// `None` la primera vez.
    pub fn load(&mut self) -> Result<Option<Session>> {
        let path = self.index_path();
        match fs::read(&path) {
            Ok(bytes) => {
                if let Ok(Value::Object(root)) = serde_json::from_slice(&bytes) {
                    self.index = Some(Value::Object(root.clone()));
                    return Ok(Some(Session::from_value(root)));
                }
                fs::rename(&path, self.root.join("session.corrupt.json"))?;
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(e.into()),
        }
        let mut tabs = Vec::new();
        for id in self.draft_ids()? {
            tabs.push(recovered(&tabs, id));
        }
        let active = tabs.first().map(|t| t.id.clone());
        Ok(active.map(|id| Session::new(tabs, Some(id))))
    }

    /// Guarda el índice solo si cambió y borra los borradores que ya nadie usa.
    /// Devuelve si escribió.
    pub fn save(&mut self, session: &Session) -> Result<bool> {
        let value = serde_json::to_value(session)?;
        if self.index.as_ref() == Some(&value) && self.index_path().exists() {
            return Ok(false);
        }
        let bytes = serde_json::to_vec(&value)?;
        write_atomic(&self.index_path(), [&bytes[..]].into_iter())?;
        self.index = Some(value);
        let keep = session.keep();
        for id in self.draft_ids()? {
            if !keep.contains(id.as_str()) {
                let _ = fs::remove_file(self.draft_path(&id)?);
            }
        }
        self.drafts.retain(|id, _| keep.contains(id.as_str()));
        Ok(true)
    }

    /// Devuelve si escribió: un texto idéntico al del disco no se repite.
    pub fn write_draft(&mut self, id: &str, text: &Rope) -> Result<bool> {
        let path = self.draft_path(id)?;
        if self.drafts.get(id) == Some(text) && path.exists() {
            return Ok(false);
        }
        write_atomic(&path, text.chunks().map(str::as_bytes))?;
        self.drafts.insert(id.to_owned(), text.clone());
        Ok(true)
    }

    pub fn read_draft(&mut self, id: &str) -> Result<Rope> {
        let bytes = fs::read(self.draft_path(id)?)?;
        let rope = crate::core::files::to_rope(&String::from_utf8_lossy(&bytes));
        self.drafts.insert(id.to_owned(), rope.clone());
        Ok(rope)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn store() -> (tempfile::TempDir, SessionStore) {
        let dir = tempfile::tempdir().unwrap();
        let store = SessionStore::new(dir.path().join("datos")).unwrap();
        (dir, store)
    }

    fn dirty(id: &str) -> SavedTab {
        SavedTab {
            id: id.into(),
            dirty: true,
            ..SavedTab::default()
        }
    }

    /// Los mismos campos que escribe la v0.1.0.
    fn v010() -> Value {
        json!({
            "focused": "left", "left": "b-2", "right": null, "split": false, "version": 1,
            "tabs": [
                { "cursor": 0, "dirty": false, "encoding": "utf-8", "eol": "crlf", "id": "a-1", "key": null,
                  "lang": "text", "mixedEol": false, "path": null, "size": 0, "stamp": null,
                  "title": "Sin título 1", "wrap": null },
                { "cursor": 7, "dirty": true, "encoding": "windows-1252", "eol": "lf", "id": "b-2",
                  "key": "c:\\x\\a.json", "lang": "json", "mixedEol": true, "path": "C:\\x\\a.json",
                  "size": 12, "stamp": "17-12", "title": "a.json", "wrap": true }
            ]
        })
    }

    #[test]
    fn v010_session_round_trips_without_touching_the_disk() {
        let (_dir, mut s) = store();
        fs::write(s.index_path(), serde_json::to_vec(&v010()).unwrap()).unwrap();
        let before = fs::metadata(s.index_path()).unwrap().modified().unwrap();
        let mut session = s.load().unwrap().unwrap();
        assert_eq!(session.active.as_deref(), Some("b-2"));
        assert_eq!(session.tabs[1].encoding, Encoding::Windows1252);
        assert!(!s.save(&session).unwrap());
        assert_eq!(
            fs::metadata(s.index_path()).unwrap().modified().unwrap(),
            before
        );

        session.tabs[1].cursor = 8;
        assert!(s.save(&session).unwrap());
        assert!(!s.save(&session).unwrap());
        let mut expected = v010();
        expected["tabs"][1]["cursor"] = json!(8);
        let disk: Value = serde_json::from_slice(&fs::read(s.index_path()).unwrap()).unwrap();
        assert_eq!(disk, expected);
    }

    #[test]
    fn split_view_from_v010_keeps_both_tabs_and_the_focused_one() {
        let mut old = v010();
        old["split"] = json!(true);
        old["right"] = json!("a-1");
        old["focused"] = json!("right");
        let Value::Object(root) = old else { panic!() };
        let session = Session::from_value(root);
        assert_eq!(session.tabs.len(), 2);
        assert_eq!(session.active.as_deref(), Some("a-1"));
    }

    #[test]
    fn unknown_fields_survive_and_unknown_values_keep_the_draft() {
        let (_dir, mut s) = store();
        s.write_draft("b-2", &"importante".into()).unwrap();
        let mut old = v010();
        old["futuro"] = json!([1]);
        old["tabs"][0]["color"] = json!("rojo");
        old["tabs"][1]["encoding"] = json!("ebcdic");
        fs::write(s.index_path(), old.to_string()).unwrap();
        let session = s.load().unwrap().unwrap();
        s.save(&session).unwrap();
        let disk: Value = serde_json::from_slice(&fs::read(s.index_path()).unwrap()).unwrap();
        assert_eq!(disk["futuro"], json!([1]));
        assert_eq!(disk["tabs"][0]["color"], "rojo");
        assert_eq!(s.read_draft("b-2").unwrap(), "importante");
    }

    #[test]
    fn session_and_drafts_survive_a_restart() {
        let (dir, mut s) = store();
        assert_eq!(s.load().unwrap(), None);
        assert!(s.write_draft("a-1", &"sin título, ñ".into()).unwrap());
        assert!(!s.write_draft("a-1", &"sin título, ñ".into()).unwrap());
        s.save(&Session::new(vec![dirty("a-1")], Some("a-1".into())))
            .unwrap();

        let mut again = SessionStore::new(dir.path().join("datos")).unwrap();
        assert_eq!(again.load().unwrap().unwrap().tabs[0].id, "a-1");
        let text = again.read_draft("a-1").unwrap();
        assert_eq!(text, "sin título, ñ");
        assert!(!again.write_draft("a-1", &text).unwrap());
    }

    #[test]
    fn unused_drafts_are_removed() {
        let (_dir, mut s) = store();
        s.write_draft("a", &"1".into()).unwrap();
        s.write_draft("b", &"2".into()).unwrap();
        fs::write(s.root.join("drafts/nota ajena.txt"), "3").unwrap();
        s.save(&Session::new(vec![dirty("b")], None)).unwrap();
        assert_eq!(s.draft_ids().unwrap(), ["b"]);
        assert!(s.root.join("drafts/nota ajena.txt").exists());
    }

    #[test]
    fn damaged_index_recovers_drafts() {
        let (_dir, mut s) = store();
        s.write_draft("a", &"importante".into()).unwrap();
        fs::write(s.index_path(), b"{ roto").unwrap();
        let session = s.load().unwrap().unwrap();
        assert_eq!(
            (session.tabs[0].id.as_str(), session.tabs[0].dirty),
            ("a", true)
        );
    }

    #[test]
    fn draft_ids_cannot_escape_the_folder() {
        let (_dir, mut s) = store();
        for id in ["", "../x", "a/b", "a\\b", "c:x"] {
            assert!(s.write_draft(id, &"x".into()).is_err(), "{id}");
        }
    }

    /// Solo lee: comprueba la sesión real de este equipo sin abrirla con la app.
    /// `cargo test -- --ignored sesion_real`
    #[test]
    #[ignore = "necesita una sesión de la v0.1.0 en este equipo"]
    fn sesion_real() {
        let path = crate::platform::data_dir().unwrap().join("session.json");
        let old: Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
        let Value::Object(root) = old.clone() else {
            panic!()
        };
        let session = Session::from_value(root);
        assert_eq!(serde_json::to_value(session).unwrap(), old);
    }
}
