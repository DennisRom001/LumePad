//! Lectura y escritura de archivos del usuario: codificación, fin de línea y conflictos.

use crate::{
    core::error::{Error, Result},
    platform,
};
use encoding_rs::{UTF_16BE, UTF_16LE, WINDOWS_1252};
use ropey::{Rope, RopeBuilder};
use serde::{Deserialize, Serialize};
use std::{
    borrow::Cow,
    fs,
    io::{Read, Seek, SeekFrom, Write},
    path::Path,
    time::UNIX_EPOCH,
};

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

#[derive(Debug, Clone)]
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

#[derive(Debug, Clone)]
pub struct SaveHeader {
    pub path: String,
    pub encoding: Encoding,
    pub eol: Eol,
    /// Si está, se rechaza el guardado cuando otro programa modificó el archivo.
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

/// Codifica por trozos: guardar un archivo grande no duplica antes todo el texto.
pub fn encode<'a>(
    chunks: impl IntoIterator<Item = &'a str>,
    encoding: Encoding,
    eol: Eol,
) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    match encoding {
        Encoding::Utf8Bom => out.extend_from_slice(b"\xEF\xBB\xBF"),
        Encoding::Utf16Le => out.extend_from_slice(b"\xFF\xFE"),
        Encoding::Utf16Be => out.extend_from_slice(b"\xFE\xFF"),
        _ => {}
    }
    for chunk in chunks {
        let text: Cow<str> = match eol {
            Eol::Crlf if chunk.contains('\n') => Cow::Owned(chunk.replace('\n', "\r\n")),
            _ => Cow::Borrowed(chunk),
        };
        match encoding {
            Encoding::Utf8 | Encoding::Utf8Bom => out.extend_from_slice(text.as_bytes()),
            Encoding::Utf16Le => out.extend(text.encode_utf16().flat_map(u16::to_le_bytes)),
            Encoding::Utf16Be => out.extend(text.encode_utf16().flat_map(u16::to_be_bytes)),
            Encoding::Windows1252 => match WINDOWS_1252.encode(&text) {
                (bytes, _, false) => out.extend_from_slice(&bytes),
                _ => return Err(Error::Unencodable("Windows-1252")),
            },
        }
    }
    Ok(out)
}

/// Fin de línea predominante (un archivo sin saltos usa el del sistema) y si hay mezcla.
/// El editor solo maneja un fin de línea por archivo; los CR sueltos también los une.
pub fn detect_eol(text: &str) -> (Eol, bool) {
    let bytes = text.as_bytes();
    let lf = memchr::memchr_iter(b'\n', bytes).count();
    let (mut cr, mut crlf) = (0, 0);
    for i in memchr::memchr_iter(b'\r', bytes) {
        cr += 1;
        crlf += usize::from(bytes.get(i + 1) == Some(&b'\n'));
    }
    let eol = match lf {
        0 if cfg!(windows) => Eol::Crlf,
        0 => Eol::Lf,
        _ if crlf * 2 > lf => Eol::Crlf,
        _ => Eol::Lf,
    };
    (eol, cr > crlf || (crlf > 0 && lf > crlf))
}

/// Texto del editor: todos los saltos quedan como `\n`.
pub fn to_rope(text: &str) -> Rope {
    let mut builder = RopeBuilder::new();
    let mut rest = text;
    while let Some(i) = memchr::memchr(b'\r', rest.as_bytes()) {
        builder.append(&rest[..i]);
        builder.append("\n");
        rest = &rest[i + 1..];
        rest = rest.strip_prefix('\n').unwrap_or(rest);
    }
    builder.append(rest);
    builder.finish()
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

pub fn read(path: &Path) -> Result<(FileInfo, Rope)> {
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
    let (eol, mixed) = detect_eol(&text);
    let mut info = describe(&path, &meta, meta.len(), encoding, eol);
    info.mixed_eol = mixed;
    Ok((info, to_rope(&text)))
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

pub fn write(header: &SaveHeader, text: &Rope) -> Result<FileInfo> {
    let path = std::path::absolute(&header.path)?;
    // Se codifica antes de abrir: si falla, el archivo original queda intacto.
    let bytes = encode(text.chunks(), header.encoding, header.eol)?;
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
            let bytes = encode(["año\n", "señal €"], encoding, Eol::Crlf).unwrap();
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
            &"año 日本".into(),
        )
        .unwrap_err();
        assert!(matches!(err, Error::Unencodable(_)));
        assert_eq!(fs::read(&path).unwrap(), b"a\xF1o");
    }

    #[test]
    fn detects_predominant_eol() {
        assert_eq!(detect_eol("a\r\nb\r\nc\n").0, Eol::Crlf);
        assert_eq!(detect_eol("a\nb\nc\r\n").0, Eol::Lf);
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
        let save =
            |stamp, text: &str| write(&header(&path, Encoding::Utf8, Eol::Lf, stamp), &text.into());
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
        let saved = write(
            &header(&path, Encoding::Utf8, Eol::Crlf, None),
            &"a\nb".into(),
        )
        .unwrap();
        let (info, text) = read(&path).unwrap();
        assert_eq!((info.stamp, text.to_string()), (saved.stamp, "a\nb".into()));
    }

    #[test]
    fn saving_grows_and_shrinks_without_leftovers() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.txt");
        for text in ["corto", "un texto bastante más largo", "x", "", "fin"] {
            write(&header(&path, Encoding::Utf8, Eol::Lf, None), &text.into()).unwrap();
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
            assert_eq!(detect_eol(text).1, mixed, "{text:?}");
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
        assert!(matches!(
            write(&to_device, &"x".into()),
            Err(Error::NotRegular)
        ));
    }

    #[test]
    fn every_line_ending_becomes_lf() {
        assert_eq!(to_rope("a\r\nb\rc\n\r\n\r").to_string(), "a\nb\nc\n\n\n");
    }
}
