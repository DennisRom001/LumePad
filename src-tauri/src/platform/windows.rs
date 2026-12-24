use std::path::Path;
use tauri::{Builder, Wry};

/// NTFS no distingue mayúsculas de minúsculas.
pub fn path_key(path: &Path) -> String {
    path.to_string_lossy().replace('/', "\\").to_lowercase()
}

pub fn prepare() {}

pub fn configure(builder: Builder<Wry>) -> Builder<Wry> {
    builder
}
