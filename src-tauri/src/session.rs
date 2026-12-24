//! Sesión persistente: `session.json` con las pestañas y un archivo por borrador.
//! Separarlos permite reescribir solo la pestaña que cambió.

use crate::{
    error::{Error, Result},
    wire,
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{
    collections::HashSet,
    fs,
    io::Write,
    path::{Path, PathBuf},
};
use tauri::{
    ipc::{Request, Response},
    State,
};

pub struct SessionStore {
    root: PathBuf,
}

#[derive(Deserialize)]
struct DraftHeader {
    id: String,
}

fn write_atomic(path: &Path, bytes: &[u8]) -> Result<()> {
    let dir = path
        .parent()
        .ok_or_else(|| Error::Invalid("ruta sin carpeta".into()))?;
    let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
    tmp.write_all(bytes)?;
    tmp.as_file().sync_all()?;
    tmp.persist(path).map_err(|e| Error::from(e.error))?;
    Ok(())
}

impl SessionStore {
    pub fn new(root: PathBuf) -> Result<Self> {
        fs::create_dir_all(root.join("drafts"))?;
        Ok(Self { root })
    }

    fn index(&self) -> PathBuf {
        self.root.join("session.json")
    }

    fn draft(&self, id: &str) -> Result<PathBuf> {
        let ok = !id.is_empty()
            && id.len() <= 64
            && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-');
        if !ok {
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
            .filter(|id| self.draft(id).is_ok())
            .collect())
    }

    /// Devuelve la sesión, `null` si es la primera vez, o `{ recovered: [ids] }`
    /// si el índice se dañó pero quedan borradores.
    pub fn load(&self) -> Result<Value> {
        let bytes = match fs::read(self.index()) {
            Ok(b) => Some(b),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            Err(e) => return Err(e.into()),
        };
        if let Some(bytes) = bytes {
            if let Ok(value @ Value::Object(_)) = serde_json::from_slice(&bytes) {
                return Ok(value);
            }
            fs::rename(self.index(), self.root.join("session.corrupt.json"))?;
        }
        let ids = self.draft_ids()?;
        Ok(if ids.is_empty() {
            Value::Null
        } else {
            json!({ "recovered": ids })
        })
    }

    /// Guarda el índice y después borra los borradores que ya nadie usa.
    pub fn save(&self, session: &Value, keep: &HashSet<String>) -> Result<()> {
        write_atomic(&self.index(), &serde_json::to_vec(session)?)?;
        for id in self.draft_ids()? {
            if !keep.contains(&id) {
                let _ = fs::remove_file(self.draft(&id)?);
            }
        }
        Ok(())
    }

    pub fn write_draft(&self, id: &str, text: &str) -> Result<()> {
        write_atomic(&self.draft(id)?, text.as_bytes())
    }

    pub fn read_draft(&self, id: &str) -> Result<Vec<u8>> {
        Ok(fs::read(self.draft(id)?)?)
    }
}

#[tauri::command(async)]
pub fn load_session(store: State<'_, SessionStore>) -> Result<Value> {
    store.load()
}

#[tauri::command(async)]
pub fn save_session(
    store: State<'_, SessionStore>,
    session: Value,
    keep: HashSet<String>,
) -> Result<()> {
    store.save(&session, &keep)
}

#[tauri::command(async)]
pub fn write_draft(store: State<'_, SessionStore>, request: Request<'_>) -> Result<()> {
    let (header, text) = wire::unpack::<DraftHeader>(wire::raw_body(&request)?)?;
    store.write_draft(&header.id, text)
}

#[tauri::command(async)]
pub fn read_draft(store: State<'_, SessionStore>, id: String) -> Result<Response> {
    store.read_draft(&id).map(Response::new)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store() -> (tempfile::TempDir, SessionStore) {
        let dir = tempfile::tempdir().unwrap();
        let store = SessionStore::new(dir.path().join("datos")).unwrap();
        (dir, store)
    }

    #[test]
    fn session_and_drafts_survive_a_restart() {
        let (dir, s) = store();
        assert_eq!(s.load().unwrap(), Value::Null);
        s.write_draft("a-1", "sin título, ñ").unwrap();
        s.save(
            &json!({ "tabs": [{ "id": "a-1" }] }),
            &HashSet::from(["a-1".into()]),
        )
        .unwrap();

        let again = SessionStore::new(dir.path().join("datos")).unwrap();
        assert_eq!(again.load().unwrap()["tabs"][0]["id"], "a-1");
        assert_eq!(again.read_draft("a-1").unwrap(), "sin título, ñ".as_bytes());
    }

    #[test]
    fn unused_drafts_are_removed() {
        let (_dir, s) = store();
        s.write_draft("a", "1").unwrap();
        s.write_draft("b", "2").unwrap();
        fs::write(s.root.join("drafts/nota ajena.txt"), "3").unwrap();
        s.save(&json!({}), &HashSet::from(["b".into()])).unwrap();
        assert_eq!(s.draft_ids().unwrap(), ["b"]);
    }

    #[test]
    fn damaged_index_recovers_drafts() {
        let (_dir, s) = store();
        s.write_draft("a", "importante").unwrap();
        fs::write(s.index(), b"{ roto").unwrap();
        assert_eq!(s.load().unwrap()["recovered"][0], "a");
    }

    #[test]
    fn draft_ids_cannot_escape_the_folder() {
        let (_dir, s) = store();
        for id in ["", "../x", "a/b", "a\\b", "c:x"] {
            assert!(s.write_draft(id, "x").is_err(), "{id}");
        }
    }
}
