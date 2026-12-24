use std::path::Path;
use tauri::{
    menu::{Menu, PredefinedMenuItem, Submenu},
    Builder, Wry,
};

/// APFS no distingue mayúsculas de minúsculas en su configuración habitual.
pub fn path_key(path: &Path) -> String {
    path.to_string_lossy().to_lowercase()
}

pub fn prepare() {}

/// Menú propio: el predeterminado se queda con Cmd+W, Cmd+H y Cmd+Z, que son del editor.
pub fn configure(builder: Builder<Wry>) -> Builder<Wry> {
    builder.menu(|app| {
        let main = Submenu::with_items(
            app,
            "Lume Pad",
            true,
            &[
                &PredefinedMenuItem::about(app, None, None)?,
                &PredefinedMenuItem::separator(app)?,
                &PredefinedMenuItem::quit(app, None)?,
            ],
        )?;
        let edit = Submenu::with_items(
            app,
            "Edición",
            true,
            &[
                &PredefinedMenuItem::cut(app, None)?,
                &PredefinedMenuItem::copy(app, None)?,
                &PredefinedMenuItem::paste(app, None)?,
                &PredefinedMenuItem::select_all(app, None)?,
            ],
        )?;
        let window = Submenu::with_items(
            app,
            "Ventana",
            true,
            &[
                &PredefinedMenuItem::minimize(app, None)?,
                &PredefinedMenuItem::fullscreen(app, None)?,
            ],
        )?;
        Menu::with_items(app, &[&main, &edit, &window])
    })
}
