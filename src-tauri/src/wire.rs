//! Formato binario del IPC: una línea JSON con metadatos, `\n` y el texto en UTF-8.
//! Evita escapar documentos enteros como cadenas JSON, que es lo caro en archivos grandes.

use crate::error::{Error, Result};
use serde::{de::DeserializeOwned, Serialize};
use tauri::ipc::{InvokeBody, Request};

pub fn pack<H: Serialize>(header: &H, text: &str) -> Result<Vec<u8>> {
    let mut out = serde_json::to_vec(header)?;
    out.reserve_exact(text.len() + 1);
    out.push(b'\n');
    out.extend_from_slice(text.as_bytes());
    Ok(out)
}

pub fn unpack<H: DeserializeOwned>(body: &[u8]) -> Result<(H, &str)> {
    let cut = body
        .iter()
        .position(|b| *b == b'\n')
        .ok_or_else(|| Error::Invalid("falta la cabecera".into()))?;
    let header = serde_json::from_slice(&body[..cut])?;
    let text = std::str::from_utf8(&body[cut + 1..]).map_err(|e| Error::Invalid(e.to_string()))?;
    Ok((header, text))
}

pub fn raw_body<'a>(request: &'a Request<'_>) -> Result<&'a [u8]> {
    match request.body() {
        InvokeBody::Raw(bytes) => Ok(bytes),
        InvokeBody::Json(_) => Err(Error::Invalid("se esperaba un cuerpo binario".into())),
    }
}
