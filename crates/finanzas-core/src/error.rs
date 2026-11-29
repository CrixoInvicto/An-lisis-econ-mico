use serde::Serialize;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("base de datos: {0}")]
    Db(#[from] rusqlite::Error),
    #[error("Excel: {0}")]
    Excel(String),
    #[error("JSON: {0}")]
    Json(#[from] serde_json::Error),
    #[error("{0} no está configurado todavía")]
    NotConfigured(&'static str),
    #[error("no encontrado: {0}")]
    NotFound(String),
    #[error("dato no válido: {0}")]
    Invalid(String),
    #[error("integración: {0}")]
    Integration(String),
}

pub type Result<T> = std::result::Result<T, Error>;

/// Los comandos de Tauri devuelven el error como texto en español.
impl Serialize for Error {
    fn serialize<S: serde::Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        s.serialize_str(&self.to_string())
    }
}
