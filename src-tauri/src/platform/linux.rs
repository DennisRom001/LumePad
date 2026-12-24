use std::path::Path;
use tauri::{Builder, Wry};

pub fn path_key(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

/// WebKitGTK puede mostrar la ventana en blanco con el controlador propietario de NVIDIA.
/// Se ejecuta al inicio de `run`, antes de crear hilos.
pub fn prepare() {
    const FLAG: &str = "WEBKIT_DISABLE_DMABUF_RENDERER";
    if Path::new("/proc/driver/nvidia/version").exists() && std::env::var_os(FLAG).is_none() {
        std::env::set_var(FLAG, "1");
    }
}

pub fn configure(builder: Builder<Wry>) -> Builder<Wry> {
    builder
}
