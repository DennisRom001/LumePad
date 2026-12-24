use serde::ser::{Serialize, SerializeStruct, Serializer};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("No se encontró el archivo")]
    NotFound,
    #[error("No tienes permiso para acceder a este archivo")]
    Denied,
    #[error("Es una carpeta, no un archivo")]
    IsDirectory,
    #[error("No es un archivo normal (dispositivo o canal del sistema)")]
    NotRegular,
    #[error("Parece un archivo binario; Lume Pad solo abre texto")]
    Binary,
    #[error("El archivo supera el límite de {0} MB")]
    TooLarge(u64),
    #[error("El archivo cambió en disco desde que lo abriste")]
    Conflict,
    #[error("Hay caracteres que no existen en la codificación {0}")]
    Unencodable(&'static str),
    #[error("Solicitud no válida: {0}")]
    Invalid(String),
    #[error("{0}")]
    Io(std::io::Error),
}

impl Error {
    fn kind(&self) -> &'static str {
        match self {
            Error::NotFound => "not-found",
            Error::Denied => "denied",
            Error::IsDirectory => "directory",
            Error::NotRegular => "not-regular",
            Error::Binary => "binary",
            Error::TooLarge(_) => "too-large",
            Error::Conflict => "conflict",
            Error::Unencodable(_) => "unencodable",
            Error::Invalid(_) => "invalid",
            Error::Io(_) => "io",
        }
    }
}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        match e.kind() {
            std::io::ErrorKind::NotFound => Error::NotFound,
            std::io::ErrorKind::PermissionDenied => Error::Denied,
            _ => Error::Io(e),
        }
    }
}

impl From<serde_json::Error> for Error {
    fn from(e: serde_json::Error) -> Self {
        Error::Invalid(e.to_string())
    }
}

/// La interfaz recibe `{ kind, message }` para decidir qué ofrecer en cada caso.
impl Serialize for Error {
    fn serialize<S: Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        let mut st = s.serialize_struct("Error", 2)?;
        st.serialize_field("kind", self.kind())?;
        st.serialize_field("message", &self.to_string())?;
        st.end()
    }
}

pub type Result<T> = std::result::Result<T, Error>;
