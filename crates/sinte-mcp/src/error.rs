//! Error de una herramienta: un mensaje en español para quien la llamó, sin rutas de fuera de la
//! carpeta de trabajo (Principio III). Vuelve al cliente como resultado con `isError: true`.

use thiserror::Error;

/// Error de una herramienta.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
#[error("{0}")]
pub struct ToolError(pub String);

impl ToolError {
    /// Error con este mensaje.
    pub fn new(message: impl Into<String>) -> Self {
        Self(message.into())
    }
}

impl From<sinte_preset::PresetError> for ToolError {
    fn from(error: sinte_preset::PresetError) -> Self {
        Self(error.to_string())
    }
}

impl From<sinte_preset::studio::ProjectError> for ToolError {
    fn from(error: sinte_preset::studio::ProjectError) -> Self {
        Self(error.to_string())
    }
}

/// Resultado de una herramienta.
pub type ToolResult<T> = Result<T, ToolError>;
