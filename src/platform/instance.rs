//! Una sola ventana por sesión: abrir la app otra vez le pasa los archivos a la que ya está.
//! Dos procesos escribiendo la misma sesión perderían borradores.

use iced::futures::channel::mpsc;
use interprocess::local_socket::{prelude::*, ConnectOptions, ListenerOptions, Name, Stream};
use std::{
    io::{self, Read, Write},
    path::{Path, PathBuf},
    thread,
};

const MAX_MESSAGE: u64 = 1 << 20;

pub enum Instance {
    /// Somos la primera. Recibe lo que pidan abrir las siguientes.
    First(mpsc::UnboundedReceiver<Vec<PathBuf>>),
    /// Ya había otra y se quedó con los archivos.
    Sent,
}

#[cfg(windows)]
fn name(data: &Path) -> io::Result<Name<'static>> {
    use std::hash::{DefaultHasher, Hash, Hasher};
    // Las tuberías son comunes a todo el equipo: la carpeta de datos distingue al usuario.
    let mut hasher = DefaultHasher::new();
    super::path_key(data).hash(&mut hasher);
    format!("lume-pad-{:016x}", hasher.finish())
        .to_ns_name::<interprocess::local_socket::GenericNamespaced>()
}

#[cfg(unix)]
fn socket(data: &Path) -> PathBuf {
    data.join("instance.sock")
}

#[cfg(unix)]
fn name(data: &Path) -> io::Result<Name<'static>> {
    socket(data).to_fs_name::<interprocess::local_socket::GenericFilePath>()
}

fn send(data: &Path, files: &[PathBuf]) -> io::Result<()> {
    let mut stream = ConnectOptions::new().name(name(data)?).connect_sync()?;
    super::allow_focus();
    stream.write_all(&serde_json::to_vec(files)?)?;
    stream.flush()
}

fn receive(stream: Stream) -> io::Result<Vec<PathBuf>> {
    let mut bytes = Vec::new();
    stream.take(MAX_MESSAGE).read_to_end(&mut bytes)?;
    Ok(serde_json::from_slice(&bytes)?)
}

pub fn claim(data: &Path, files: &[PathBuf]) -> io::Result<Instance> {
    if send(data, files).is_ok() {
        return Ok(Instance::Sent);
    }
    // Nadie respondió: el archivo que quede es de un cierre inesperado.
    #[cfg(unix)]
    let _ = std::fs::remove_file(socket(data));
    let listener = match ListenerOptions::new().name(name(data)?).create_sync() {
        Ok(listener) => listener,
        // Otra se abrió a la vez y llegó antes.
        Err(_) => return send(data, files).map(|()| Instance::Sent),
    };
    let (tx, rx) = mpsc::unbounded();
    thread::Builder::new()
        .name("instancia".into())
        .stack_size(128 * 1024)
        .spawn(move || {
            for stream in listener.incoming().flatten() {
                if let Ok(files) = receive(stream) {
                    if tx.unbounded_send(files).is_err() {
                        break;
                    }
                }
            }
        })?;
    Ok(Instance::First(rx))
}

#[cfg(test)]
mod tests {
    use super::*;
    use iced::futures::{executor::block_on, StreamExt};

    #[test]
    fn the_second_one_hands_over_its_files() {
        let dir = tempfile::tempdir().unwrap();
        let Instance::First(mut rx) = claim(dir.path(), &[]).unwrap() else {
            panic!("no había otra");
        };
        let files = [PathBuf::from("ñandú.txt"), PathBuf::from("b c.md")];
        assert!(matches!(claim(dir.path(), &files), Ok(Instance::Sent)));
        assert_eq!(block_on(rx.next()).unwrap(), files);
        // Sin archivos también avisa, para traer la ventana al frente.
        assert!(matches!(claim(dir.path(), &[]), Ok(Instance::Sent)));
        assert!(block_on(rx.next()).unwrap().is_empty());
        let other = tempfile::tempdir().unwrap();
        assert!(matches!(claim(other.path(), &[]), Ok(Instance::First(_))));
    }
}
