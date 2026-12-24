//! Diferencias entre sistemas operativos. El resto del código no usa `cfg`.

pub mod instance;
pub mod update;

use std::path::{Path, PathBuf};

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(windows)]
mod windows;

#[cfg(target_os = "linux")]
pub use linux::*;
#[cfg(target_os = "macos")]
pub use macos::*;
#[cfg(windows)]
pub use windows::*;

/// Peticiones de macOS a la app abierta. En los demás sistemas llegan como otra instancia.
pub enum Request {
    Open(Vec<PathBuf>),
    Quit,
}

#[cfg(not(target_os = "macos"))]
pub fn requests() -> iced::futures::channel::mpsc::UnboundedReceiver<Request> {
    iced::futures::channel::mpsc::unbounded().1
}

/// Carpeta desde la que se abrió la app. El lanzador de la AppImage cambia la actual.
pub fn start_dir() -> PathBuf {
    match (std::env::var_os("APPIMAGE"), std::env::var_os("OWD")) {
        (Some(_), Some(dir)) => dir.into(),
        _ => std::env::current_dir().unwrap_or_default(),
    }
}

const ID: &str = match option_env!("LUMEPAD_TEST_ID") {
    Some(id) => id,
    None => "app.lumepad.desktop",
};

/// La misma carpeta que usaba la v0.1.0, para heredar la sesión y los borradores.
pub fn data_dir() -> Option<PathBuf> {
    match std::env::var_os("LUMEPAD_DATA_DIR") {
        Some(dir) => Some(dir.into()),
        None => Some(dirs::data_dir()?.join(ID)),
    }
}

/// Archivos recibidos por línea de comandos ("Abrir con…" en Windows y Linux).
pub fn files_from_args<I: IntoIterator<Item = String>>(args: I, cwd: &Path) -> Vec<PathBuf> {
    args.into_iter()
        .skip(1)
        .filter(|a| !a.starts_with('-'))
        .map(|a| match a.starts_with("file://") {
            true => url::Url::parse(&a)
                .ok()
                .and_then(|u| u.to_file_path().ok())
                .unwrap_or_else(|| PathBuf::from(&a)),
            false => cwd.join(a),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn args_become_absolute_paths() {
        let cwd = std::env::temp_dir();
        let args = ["lume-pad", "--flag", "notas.txt"].map(String::from);
        assert_eq!(files_from_args(args, &cwd), [cwd.join("notas.txt")]);
    }

    #[test]
    fn file_urls_are_decoded() {
        let path = std::env::temp_dir().join("mis notas.txt");
        let url = url::Url::from_file_path(&path).unwrap().to_string();
        assert_eq!(files_from_args(["x".into(), url], Path::new("")), [path]);
    }
}
