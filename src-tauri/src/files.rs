//! Lectura y escritura de archivos del usuario: codificación, fin de línea y conflictos.

use crate::{
    error::{Error, Result},
    platform, wire,
};
use encoding_rs::{UTF_16BE, UTF_16LE, WINDOWS_1252};
use serde::{Deserialize, Serialize};
use std::{
    borrow::Cow,
    fs,
    io::{Read, Seek, SeekFrom, Write},
    path::Path,
    time::UNIX_EPOCH,
};
use tauri::ipc::{Request, Response};

const MAX_MB: u64 = 256;
const BINARY_PROBE: usize = 8192;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Encoding {
    #[serde(rename = "utf-8")]
    Utf8,
    #[serde(rename = "utf-8-bom")]
    Utf8Bom,
    #[serde(rename = "utf-16le")]
    Utf16Le,
    #[serde(rename = "utf-16be")]
    Utf16Be,
    #[serde(rename = "windows-1252")]
    Windows1252,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Eol {
    Lf,
    Crlf,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileInfo {
    pub path: String,
    /// Identidad del archivo: evita abrir dos veces el mismo en sistemas sin distinción de mayúsculas.
    pub key: String,
    pub name: String,
    pub encoding: Encoding,
    pub eol: Eol,
    /// Fecha y tamaño en disco; si cambian, otro programa modificó el archivo.
    pub stamp: String,
    /// Mezcla LF y CRLF o tiene CR sueltos: guardar cambiará algunos finales de línea.
    pub mixed_eol: bool,
    pub size: u64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveHeader {
    pub path: String,
    pub encoding: Encoding,
    pub eol: Eol,
    /// Si viene, se rechaza el guardado cuando otro programa modificó el archivo.
    pub expected_stamp: Option<String>,
}

pub fn decode(bytes: &[u8]) -> Result<(Cow<'_, str>, Encoding)> {
    if let Some(rest) = bytes.strip_prefix(b"\xEF\xBB\xBF") {
        if let Ok(text) = std::str::from_utf8(rest) {
            return Ok((Cow::Borrowed(text), Encoding::Utf8Bom));
        }
    }
    for (bom, codec, encoding) in [
        (b"\xFF\xFE", UTF_16LE, Encoding::Utf16Le),
        (b"\xFE\xFF", UTF_16BE, Encoding::Utf16Be),
    ] {
        if let Some(rest) = bytes.strip_prefix(bom) {
            // Con errores no se podría volver a guardar sin perder datos.
            return match codec.decode_without_bom_handling(rest) {
                (text, false) => Ok((text, encoding)),
                _ => Err(Error::Binary),
            };
        }
    }
    if bytes[..bytes.len().min(BINARY_PROBE)].contains(&0) {
        return Err(Error::Binary);
    }
    match std::str::from_utf8(bytes) {
        Ok(text) => Ok((Cow::Borrowed(text), Encoding::Utf8)),
        // Lo habitual en archivos antiguos de Windows en español.
        Err(_) => Ok((
            WINDOWS_1252.decode_without_bom_handling(bytes).0,
            Encoding::Windows1252,
        )),
    }
}

pub fn encode(text: &str, encoding: Encoding, eol: Eol) -> Result<Cow<'_, [u8]>> {
    let text: Cow<str> = match eol {
        Eol::Lf => Cow::Borrowed(text),
        Eol::Crlf => Cow::Owned(text.replace('\n', "\r\n")),
    };
    let utf16 = |bom: u16, to: fn(u16) -> [u8; 2]| -> Vec<u8> {
        std::iter::once(bom)
            .chain(text.encode_utf16())
            .flat_map(to)
            .collect()
    };
    Ok(match encoding {
        Encoding::Utf8 => match text {
            Cow::Borrowed(t) => Cow::Borrowed(t.as_bytes()),
            Cow::Owned(t) => Cow::Owned(t.into_bytes()),
        },
        Encoding::Utf8Bom => Cow::Owned([b"\xEF\xBB\xBF", text.as_bytes()].concat()),
        Encoding::Utf16Le => Cow::Owned(utf16(0xFEFF, u16::to_le_bytes)),
        Encoding::Utf16Be => Cow::Owned(utf16(0xFEFF, u16::to_be_bytes)),
        Encoding::Windows1252 => match WINDOWS_1252.encode(&text) {
            (bytes, _, false) => Cow::Owned(bytes.into_owned()),
            _ => return Err(Error::Unencodable("Windows-1252")),
        },
    })
}

/// Fin de línea predominante; un archivo sin saltos usa el del sistema.
pub fn detect_eol(text: &str) -> Eol {
    let total = text.bytes().filter(|b| *b == b'\n').count();
    if total == 0 {
        return if cfg!(windows) { Eol::Crlf } else { Eol::Lf };
    }
    if text.matches("\r\n").count() * 2 > total {
        Eol::Crlf
    } else {
        Eol::Lf
    }
}

/// El editor solo maneja un fin de línea por archivo; los CR sueltos también los une.
fn has_mixed_eol(text: &str) -> bool {
    let count = |byte| text.bytes().filter(|b| *b == byte).count();
    let crlf = text.matches("\r\n").count();
    count(b'\r') > crlf || (crlf > 0 && count(b'\n') > crlf)
}

fn stamp(meta: &fs::Metadata, len: u64) -> String {
    let modified = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_nanos());
    format!("{modified}-{len}")
}

/// Metadatos de un archivo normal. Un FIFO o un dispositivo bloquearía la lectura.
fn regular(path: &Path) -> Result<fs::Metadata> {
    let meta = fs::metadata(path)?;
    if meta.is_dir() {
        return Err(Error::IsDirectory);
    }
    if !meta.is_file() {
        return Err(Error::NotRegular);
    }
    Ok(meta)
}

fn describe(path: &Path, meta: &fs::Metadata, len: u64, encoding: Encoding, eol: Eol) -> FileInfo {
    FileInfo {
        path: path.to_string_lossy().into_owned(),
        key: platform::path_key(path),
        name: path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default(),
        encoding,
        eol,
        stamp: stamp(meta, len),
        mixed_eol: false,
        size: len,
    }
}

pub fn read(path: &Path) -> Result<Vec<u8>> {
    let path = std::path::absolute(path)?;
    // La marca se toma antes de leer: si alguien escribe entretanto, quedará
    // anticuada y el próximo guardado avisará en lugar de borrar ese cambio.
    let meta = regular(&path)?;
    let limit = MAX_MB * 1024 * 1024;
    let mut bytes = Vec::with_capacity(meta.len().min(limit) as usize);
    // El límite se aplica a lo leído: un log puede crecer después de consultarlo.
    fs::File::open(&path)?
        .take(limit + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > limit {
        return Err(Error::TooLarge(MAX_MB));
    }
    let (text, encoding) = decode(&bytes)?;
    let mut info = describe(&path, &meta, meta.len(), encoding, detect_eol(&text));
    info.mixed_eol = has_mixed_eol(&text);
    wire::pack(&info, &text)
}

/// Sustituye el contenido sin vaciar antes el archivo, conservando permisos y enlaces.
/// Lo que excede el tamaño anterior se escribe primero: si no hay espacio, se deshace
/// y el original queda intacto. Un corte a mitad del resto lo cubre el borrador.
fn replace_contents(path: &Path, bytes: &[u8]) -> Result<()> {
    let existed = path.try_exists()?;
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .open(path)?;
    let old_len = file.metadata()?.len();
    let shared = bytes.len().min(old_len as usize);

    if bytes.len() > shared {
        let grown = file
            .seek(SeekFrom::Start(old_len))
            .and_then(|_| file.write_all(&bytes[shared..]))
            .and_then(|_| file.sync_all());
        if let Err(e) = grown {
            let _ = file.set_len(old_len);
            drop(file);
            if !existed {
                let _ = fs::remove_file(path);
            }
            return Err(e.into());
        }
    }
    file.rewind()?;
    file.write_all(&bytes[..shared])?;
    file.set_len(bytes.len() as u64)?;
    file.sync_all()?;
    Ok(())
}

pub fn write(header: &SaveHeader, text: &str) -> Result<FileInfo> {
    let path = std::path::absolute(&header.path)?;
    // Se codifica antes de abrir: si falla, el archivo original queda intacto.
    let bytes = encode(text, header.encoding, header.eol)?;
    match regular(&path) {
        Ok(meta) => {
            let changed = |expected: &String| *expected != stamp(&meta, meta.len());
            if header.expected_stamp.as_ref().is_some_and(changed) {
                return Err(Error::Conflict);
            }
        }
        Err(Error::NotFound) => {}
        Err(e) => return Err(e),
    }
    replace_contents(&path, &bytes)?;
    // Con el tamaño que escribimos: si ya hay otro, el siguiente guardado lo detecta.
    let meta = fs::metadata(&path)?;
    Ok(describe(
        &path,
        &meta,
        bytes.len() as u64,
        header.encoding,
        header.eol,
    ))
}

#[tauri::command(async)]
pub fn read_file(path: String) -> Result<Response> {
    read(Path::new(&path)).map(Response::new)
}

#[tauri::command(async)]
pub fn save_file(request: Request<'_>) -> Result<FileInfo> {
    let (header, text) = wire::unpack::<SaveHeader>(wire::raw_body(&request)?)?;
    write(&header, text)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn header(
        path: &Path,
        encoding: Encoding,
        eol: Eol,
        expected_stamp: Option<String>,
    ) -> SaveHeader {
        SaveHeader {
            path: path.to_string_lossy().into_owned(),
            encoding,
            eol,
            expected_stamp,
        }
    }

    #[test]
    fn every_encoding_round_trips() {
        for encoding in [
            Encoding::Utf8,
            Encoding::Utf8Bom,
            Encoding::Utf16Le,
            Encoding::Utf16Be,
            Encoding::Windows1252,
        ] {
            let bytes = encode("año\nseñal €", encoding, Eol::Crlf).unwrap();
            let (text, found) = decode(&bytes).unwrap();
            assert_eq!(text, "año\r\nseñal €");
            assert_eq!(found, encoding);
        }
    }

    #[test]
    fn ansi_never_replaces_characters_silently() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("viejo.txt");
        fs::write(&path, b"a\xF1o").unwrap();
        let err = write(
            &header(&path, Encoding::Windows1252, Eol::Lf, None),
            "año 日本",
        )
        .unwrap_err();
        assert!(matches!(err, Error::Unencodable(_)));
        assert_eq!(fs::read(&path).unwrap(), b"a\xF1o");
    }

    #[test]
    fn detects_predominant_eol() {
        assert_eq!(detect_eol("a\r\nb\r\nc\n"), Eol::Crlf);
        assert_eq!(detect_eol("a\nb\nc\r\n"), Eol::Lf);
    }

    #[test]
    fn rejects_binary_and_directories() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("x.bin");
        fs::write(&path, b"PK\x03\x04\x00\x00").unwrap();
        assert!(matches!(read(&path), Err(Error::Binary)));
        assert!(matches!(read(dir.path()), Err(Error::IsDirectory)));
        assert!(matches!(
            read(&dir.path().join("nada")),
            Err(Error::NotFound)
        ));
    }

    #[test]
    fn external_change_is_a_conflict() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.txt");
        let save = |stamp, text| write(&header(&path, Encoding::Utf8, Eol::Lf, stamp), text);
        let first = save(None, "uno").unwrap();
        let second = save(Some(first.stamp), "dos").unwrap();

        // Mismo instante de modificación, distinto tamaño: también es un cambio.
        let time = fs::metadata(&path).unwrap().modified().unwrap();
        fs::write(&path, "externo").unwrap();
        let file = fs::File::options().write(true).open(&path).unwrap();
        file.set_modified(time).unwrap();
        drop(file);

        let err = save(Some(second.stamp), "tres");
        assert!(matches!(err, Err(Error::Conflict)));
        assert!(matches!(
            save(Some(String::new()), "tres"),
            Err(Error::Conflict)
        ));
        assert_eq!(fs::read_to_string(&path).unwrap(), "externo");
    }

    #[test]
    fn stamp_from_reading_matches_the_saved_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.txt");
        let saved = write(&header(&path, Encoding::Utf8, Eol::Crlf, None), "a\nb").unwrap();
        let packed = read(&path).unwrap();
        let (info, _) = wire::unpack::<serde_json::Value>(&packed).unwrap();
        assert_eq!(info["stamp"], saved.stamp);
    }

    #[test]
    fn saving_grows_and_shrinks_without_leftovers() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.txt");
        for text in ["corto", "un texto bastante más largo", "x", "", "fin"] {
            write(&header(&path, Encoding::Utf8, Eol::Lf, None), text).unwrap();
            assert_eq!(fs::read_to_string(&path).unwrap(), text);
        }
    }

    #[test]
    fn mixed_line_endings_are_reported() {
        for (text, mixed) in [
            ("a\nb\n", false),
            ("a\r\nb\r\n", false),
            ("", false),
            ("a\nb\r\n", true),
            ("10%\r20%\r\n", true),
            ("mac\rclásico", true),
        ] {
            assert_eq!(has_mixed_eol(text), mixed, "{text:?}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn devices_are_rejected() {
        assert!(matches!(
            read(Path::new("/dev/zero")),
            Err(Error::NotRegular)
        ));
        let to_device = header(Path::new("/dev/null"), Encoding::Utf8, Eol::Lf, None);
        assert!(matches!(write(&to_device, "x"), Err(Error::NotRegular)));
    }

    #[test]
    fn wire_format_keeps_text_after_header() {
        let packed = wire::pack(&serde_json::json!({ "id": "a" }), "uno\ndos").unwrap();
        let (h, text) = wire::unpack::<serde_json::Value>(&packed).unwrap();
        assert_eq!((h["id"].as_str(), text), (Some("a"), "uno\ndos"));
    }
}
