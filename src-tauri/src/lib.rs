mod error;
mod files;
mod platform;
mod session;
mod wire;

use std::{
    path::{Path, PathBuf},
    sync::Mutex,
};
use tauri::{AppHandle, Emitter, Manager, State};

/// Archivos que pidió abrir el sistema. La interfaz los recoge al estar lista,
/// así no se pierden los que llegan durante el arranque.
#[derive(Default)]
struct PendingFiles(Mutex<Vec<String>>);

#[tauri::command]
fn take_pending_files(pending: State<'_, PendingFiles>) -> Vec<String> {
    std::mem::take(&mut *pending.0.lock().unwrap())
}

/// Tras instalar una actualización en macOS y Linux; en Windows reinicia el instalador.
#[tauri::command]
fn restart_app(app: AppHandle) {
    app.request_restart();
}

fn request_open(app: &AppHandle, files: Vec<PathBuf>) {
    if !files.is_empty() {
        app.state::<PendingFiles>()
            .0
            .lock()
            .unwrap()
            .extend(files.into_iter().map(|p| p.to_string_lossy().into_owned()));
        let _ = app.emit("open-files", ());
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    platform::prepare();

    let builder = tauri::Builder::default()
        // Debe registrarse primero: una segunda instancia solo reenvía sus archivos.
        .plugin(tauri_plugin_single_instance::init(|app, args, cwd| {
            request_open(app, platform::files_from_args(args, Path::new(&cwd)));
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(PendingFiles::default())
        .setup(|app| {
            app.manage(session::SessionStore::new(app.path().app_data_dir()?)?);
            let cwd = std::env::current_dir().unwrap_or_default();
            request_open(
                app.handle(),
                platform::files_from_args(std::env::args(), &cwd),
            );
            // La ventana se crea al final: la interfaz ya encuentra el estado registrado.
            let window = &app.config().app.windows[0];
            let window = tauri::WebviewWindowBuilder::from_config(app.handle(), window)?.build()?;
            // Evita el destello blanco mientras carga la interfaz en modo oscuro (#161715).
            if matches!(window.theme(), Ok(tauri::Theme::Dark)) {
                let _ = window.set_background_color(Some(tauri::window::Color(22, 23, 21, 255)));
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            take_pending_files,
            restart_app,
            files::read_file,
            files::save_file,
            session::load_session,
            session::save_session,
            session::write_draft,
            session::read_draft,
        ]);

    platform::configure(builder)
        .build(tauri::generate_context!())
        .expect("no se pudo iniciar Lume Pad")
        .run(|_app, _event| {
            // Finder entrega los archivos como evento, no como argumentos.
            #[cfg(target_os = "macos")]
            if let tauri::RunEvent::Opened { urls } = _event {
                request_open(
                    _app,
                    urls.iter().filter_map(|u| u.to_file_path().ok()).collect(),
                );
            }
        });
}
