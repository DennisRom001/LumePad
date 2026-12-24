use std::path::Path;

/// NTFS no distingue mayúsculas de minúsculas.
pub fn path_key(path: &Path) -> String {
    path.to_string_lossy().replace('/', "\\").to_lowercase()
}

pub const EMOJI_FONT: &str = "Segoe UI Emoji";

/// Windows solo deja traer una ventana al frente si quien tiene el foco lo permite.
pub fn allow_focus() {
    use windows_sys::Win32::UI::WindowsAndMessaging::{AllowSetForegroundWindow, ASFW_ANY};
    // SAFETY: no recibe punteros; si falla, solo parpadea la barra de tareas.
    unsafe { AllowSetForegroundWindow(ASFW_ANY) };
}
