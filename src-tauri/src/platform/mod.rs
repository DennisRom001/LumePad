//! Diferencias entre sistemas operativos. El resto del código no usa `cfg`.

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

/// Archivos recibidos por línea de comandos ("Abrir con…" en Windows y Linux).
pub fn files_from_args<I: IntoIterator<Item = String>>(args: I, cwd: &Path) -> Vec<PathBuf> {
    args.into_iter()
        .skip(1)
        .filter(|a| !a.starts_with('-'))
        .map(|a| match a.starts_with("file://") {
            true => tauri::Url::parse(&a)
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
        let url = tauri::Url::from_file_path(&path).unwrap().to_string();
        assert_eq!(files_from_args(["x".into(), url], Path::new("")), [path]);
    }
}
