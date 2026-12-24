//! Actualizaciones: `latest.json` de GitHub, firma minisign y el instalador de cada sistema.
//! Todo bloquea, así que se llama desde otro hilo.

use cargo_packager_updater::{semver::Version, Config, Error as Cause, UpdaterBuilder};
use std::{path::Path, time::Duration};

pub use cargo_packager_updater::Update;

const URL: &str = match option_env!("LUMEPAD_TEST_UPDATE_URL") {
    Some(url) => url,
    None => "https://github.com/DennisRom001/LumePad/releases/latest/download/latest.json",
};
/// La misma llave que la v0.1.0: sin ella no aceptaría esta versión, ni esta las siguientes.
const PUBKEY: &str = match option_env!("LUMEPAD_TEST_UPDATE_PUBKEY") {
    Some(key) => key,
    None => "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IDI5Q0Q1NzE3RUVCN0IzNUEKUldSYXM3ZnVGMWZOS1N5MWp5czhGWjk2REU0WEsraFVRNFVLUG1zRVFEeTNpT3h2elRJV3YydGgK",
};
pub const VERSION: &str = match option_env!("LUMEPAD_TEST_VERSION") {
    Some(version) => version,
    None => env!("CARGO_PKG_VERSION"),
};

/// La clave de esta copia en `latest.json`. `None` si no la puso un instalador que sepa
/// reemplazarla: un `.deb` lo actualiza el sistema y un ejecutable suelto, el usuario.
fn target() -> Option<&'static str> {
    let exe = std::env::current_exe().ok()?;
    target_of(
        &exe,
        std::env::var_os("ProgramFiles").as_deref().map(Path::new),
    )
}

fn target_of(exe: &Path, programs: Option<&Path>) -> Option<&'static str> {
    if cfg!(windows) {
        if exe.with_file_name("uninstall.exe").exists() {
            return Some("windows-x86_64-nsis");
        }
        // El MSI instala para todo el equipo.
        return programs
            .is_some_and(|p| exe.starts_with(p))
            .then_some("windows-x86_64-msi");
    }
    if cfg!(target_os = "macos") {
        let bundled = exe.parent()?.ends_with("Contents/MacOS");
        return bundled.then_some(match cfg!(target_arch = "aarch64") {
            true => "darwin-aarch64-app",
            false => "darwin-x86_64-app",
        });
    }
    std::env::var_os("APPIMAGE").map(|_| "linux-x86_64-appimage")
}

pub fn supported() -> bool {
    target().is_some()
}

/// Explica los fallos habituales y conserva siempre el error original.
fn describe(error: Cause) -> String {
    let reason = match &error {
        Cause::Reqwest(_) | Cause::Network(_) => "No se pudo conectar con GitHub",
        Cause::ReleaseNotFound | Cause::Serialization(_) => {
            "GitHub no devolvió una versión publicada"
        }
        Cause::TargetNotFound(_) | Cause::UnsupportedUpdateFormat => {
            "La versión publicada no incluye este sistema"
        }
        Cause::Minisign(_) | Cause::Base64(_) | Cause::SignatureUtf8(_) => {
            "La firma no es válida; no se instaló nada"
        }
        _ => "No se pudo actualizar",
    };
    format!("{reason} ({error})")
}

pub fn check() -> Result<Option<Update>, String> {
    let Some(target) = target() else {
        return Ok(None);
    };
    // El instalador que trajo esta versión ya no hace falta.
    #[cfg(windows)]
    let _ = std::fs::remove_dir_all(downloads());
    find(URL, PUBKEY, VERSION, target).map_err(describe)
}

fn find(url: &str, key: &str, version: &str, target: &str) -> Result<Option<Update>, Cause> {
    let config = Config {
        endpoints: vec![url.parse()?],
        pubkey: key.into(),
        windows: None,
    };
    let mut found = UpdaterBuilder::new(Version::parse(version)?, config)
        .target(target)
        .timeout(Duration::from_secs(20))
        .build()?
        .check()?;
    if let Some(update) = &mut found {
        // Con una conexión lenta la descarga tarda más que la consulta.
        update.timeout = Some(Duration::from_secs(30 * 60));
    }
    Ok(found)
}

/// Descarga y comprueba la firma. `progress` recibe el porcentaje cuando cambia.
pub fn download(update: &Update, progress: impl Fn(u8)) -> Result<Vec<u8>, String> {
    let state = std::cell::Cell::new((0u64, 0u8));
    let step = |bytes: usize, total: Option<u64>| {
        let (received, shown) = state.get();
        let received = received + bytes as u64;
        let percent = match total {
            Some(total) if total > 0 => (received * 100 / total).min(100) as u8,
            _ => 0,
        };
        state.set((received, percent));
        if percent != shown {
            progress(percent);
        }
    };
    update.download_extended(step, || {}).map_err(describe)
}

/// Instala. En Windows solo lanza el instalador, que espera a que la app se cierre: si el
/// sistema no lo deja arrancar, la app sigue abierta y puede explicarlo.
#[cfg(not(windows))]
pub fn install(update: &Update, bytes: Vec<u8>) -> Result<(), String> {
    update.install(bytes).map_err(describe)
}

#[cfg(windows)]
pub fn install(update: &Update, bytes: Vec<u8>) -> Result<(), String> {
    launch(&bytes, update.target.ends_with("msi")).map_err(|error| blocked(&error))
}

#[cfg(windows)]
fn blocked(error: &std::io::Error) -> String {
    match error.raw_os_error() {
        // ERROR_SYSTEM_INTEGRITY_POLICY_VIOLATION
        Some(4551) => "Windows bloqueó el instalador (Control inteligente de aplicaciones). \
             No se cambió nada: sigues en esta versión"
            .into(),
        _ => format!("No se pudo abrir el instalador ({error})"),
    }
}

#[cfg(windows)]
fn downloads() -> std::path::PathBuf {
    std::env::temp_dir().join("lume-pad-update")
}

#[cfg(windows)]
fn launch(bytes: &[u8], msi: bool) -> std::io::Result<()> {
    use std::{fs, process::Command};
    let dir = downloads();
    match fs::remove_dir_all(&dir) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e),
        _ => fs::create_dir(&dir)?,
    }
    let file = dir.join(if msi { "setup.msi" } else { "setup.exe" });
    fs::write(&file, bytes)?;
    let mut command = if msi {
        let mut command = Command::new("msiexec.exe");
        command
            .arg("/i")
            .arg(&file)
            .args(["/passive", "/promptrestart", "AUTOLAUNCHAPP=True"]);
        command
    } else {
        let mut command = Command::new(&file);
        // Con barra de progreso, reabre la app y respeta los accesos directos borrados.
        command.args(["/P", "/R", "/UPDATE"]);
        command
    };
    let started = command.spawn().map(drop);
    if started.is_err() {
        let _ = fs::remove_dir_all(&dir);
    }
    started
}

/// Abre la versión nueva cuando esta ya se haya cerrado; si no, le cedería sus archivos.
#[cfg(unix)]
pub fn relaunch() {
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    // `open` la abre como lo haría Finder, a partir de la carpeta .app.
    let (app, script) = match exe.ancestors().nth(3) {
        Some(bundle) if cfg!(target_os = "macos") => {
            (bundle.to_path_buf(), "sleep 1; exec open -n \"$0\"")
        }
        _ => {
            let app = std::env::var_os("APPIMAGE").map_or(exe, Into::into);
            (app, "sleep 1; exec \"$0\"")
        }
    };
    let _ = std::process::Command::new("/bin/sh")
        .args(["-c", script])
        .arg(app)
        .spawn();
}

#[cfg(windows)]
pub fn relaunch() {}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        fs,
        io::{Read, Write},
        net::TcpListener,
        thread,
    };

    /// Par de prueba, sin relación con la llave de las versiones publicadas.
    const KEY: &str = include_str!("../../tests/update/test.pub");
    const SIGNATURE: &str = include_str!("../../tests/update/installer.bin.sig");
    const INSTALLER: &[u8] = include_bytes!("../../tests/update/installer.bin");

    /// Servidor mínimo que responde siempre con estos archivos.
    fn serve(files: Vec<(&'static str, Vec<u8>)>) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let root = base.clone();
        thread::spawn(move || {
            for mut stream in listener.incoming().flatten() {
                let mut buffer = [0; 4096];
                let read = stream.read(&mut buffer).unwrap_or(0);
                let line = String::from_utf8_lossy(&buffer[..read]).into_owned();
                let path = line.split(' ').nth(1).unwrap_or("");
                let found = files.iter().find(|(name, _)| *name == path);
                let (code, body) = match found {
                    Some((_, body)) => ("200 OK", body.clone()),
                    None => ("404 Not Found", Vec::new()),
                };
                let body = match String::from_utf8(body) {
                    Ok(text) => text.replace("{base}", &root).into_bytes(),
                    Err(e) => e.into_bytes(),
                };
                let head = format!(
                    "HTTP/1.1 {code}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = stream.write_all(head.as_bytes());
                let _ = stream.write_all(&body);
            }
        });
        base
    }

    fn manifest(signature: &str) -> Vec<u8> {
        serde_json::json!({
            "version": "0.3.0",
            "pub_date": "2026-12-24T02:37:33.036Z",
            "platforms": {
                "windows-x86_64-nsis": {
                    "signature": signature.trim(), "url": "{base}/x.exe", "format": "nsis"
                }
            }
        })
        .to_string()
        .into_bytes()
    }

    fn look(base: &str, version: &str, target: &str) -> Result<Option<Update>, String> {
        let url = format!("{base}/latest.json");
        find(&url, KEY.trim(), version, target).map_err(describe)
    }

    #[test]
    fn finds_downloads_and_verifies() {
        let base = serve(vec![
            ("/latest.json", manifest(SIGNATURE)),
            ("/x.exe", INSTALLER.to_vec()),
        ]);
        let nsis = "windows-x86_64-nsis";
        assert!(look(&base, "0.3.0", nsis).unwrap().is_none());
        assert!(
            look(&base, "0.4.0", nsis).unwrap().is_none(),
            "no retrocede"
        );
        let update = look(&base, "0.2.0", nsis).unwrap().unwrap();
        let last = std::cell::Cell::new(0);
        assert_eq!(download(&update, |p| last.set(p)).unwrap(), INSTALLER);
        assert_eq!(last.get(), 100);
        let error = look(&base, "0.2.0", "darwin-aarch64-app").unwrap_err();
        assert!(error.starts_with("La versión publicada no incluye"));
    }

    #[test]
    fn tampered_or_missing_files_are_refused() {
        let mut changed = INSTALLER.to_vec();
        changed[0] ^= 1;
        let base = serve(vec![
            ("/latest.json", manifest(SIGNATURE)),
            ("/x.exe", changed),
        ]);
        let update = look(&base, "0.2.0", "windows-x86_64-nsis")
            .unwrap()
            .unwrap();
        let error = download(&update, |_| {}).unwrap_err();
        assert!(error.starts_with("La firma no es válida"), "{error}");

        let error = look(&serve(Vec::new()), "0.2.0", "x").unwrap_err();
        assert!(error.starts_with("GitHub no devolvió"), "{error}");
        // Un puerto cerrado.
        let error = look("http://127.0.0.1:9", "0.2.0", "x").unwrap_err();
        assert!(error.starts_with("No se pudo conectar"), "{error}");
    }

    #[cfg(windows)]
    #[test]
    fn an_installer_that_cannot_start_is_an_error() {
        // Los bytes no son un programa: Windows se niega y no queda nada en el disco.
        let error = launch(INSTALLER, false).unwrap_err();
        assert!(blocked(&error).starts_with("No se pudo abrir el instalador"));
        assert!(!downloads().exists());
        let policy = std::io::Error::from_raw_os_error(4551);
        assert!(blocked(&policy).starts_with("Windows bloqueó el instalador"));
    }

    #[cfg(windows)]
    #[test]
    fn knows_which_installer_put_it_here() {
        let dir = tempfile::tempdir().unwrap();
        let exe = dir.path().join("lume-pad.exe");
        assert_eq!(target_of(&exe, None), None);
        assert_eq!(
            target_of(&exe, Some(dir.path())),
            Some("windows-x86_64-msi")
        );
        fs::write(dir.path().join("uninstall.exe"), "").unwrap();
        assert_eq!(target_of(&exe, None), Some("windows-x86_64-nsis"));
    }
}
