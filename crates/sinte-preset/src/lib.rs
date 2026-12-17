//! # sinte-preset
//!
//! Presets de Sinte (spec 005): formato JSON con claves estables, presets de fábrica y
//! biblioteca de presets de usuario en disco (o en un almacén de texto en la versión web,
//! spec 015). Nunca se usa desde el hilo de audio: los
//! presets se aplican a través de `ParamStore`, como cualquier otro cambio del panel.
#![forbid(unsafe_code)]

pub mod drums;
pub mod factory;
pub mod format;
pub mod library;
pub mod sampler;
pub mod singer;
pub mod studio;
pub mod text_store;

pub use factory::{factory, factory_names, factory_presets};
pub use format::{Decoded, DecodedOf, Preset, PresetFormat, SinteFormat, from_json, to_json};
pub use library::{
    PresetLibrary, PresetLibraryOf, default_dir, load_path, load_path_as, validate_name,
};

use thiserror::Error;

/// Error de presets. Los mensajes no incluyen rutas (Principio III).
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum PresetError {
    /// Nombre no válido.
    #[error("nombre de preset no válido: {0}")]
    InvalidName(&'static str),
    /// El preset no existe.
    #[error("el preset no existe")]
    NotFound,
    /// Archivo mayor que el límite.
    #[error("el archivo de preset es demasiado grande (máximo 64 KiB)")]
    TooLarge,
    /// JSON mal formado (línea, columna).
    #[error("el preset no es JSON válido (línea {0}, columna {1})")]
    Json(usize, usize),
    /// No es un preset de Sinte.
    #[error("el archivo no es un preset de Sinte")]
    WrongFormat,
    /// Versión más nueva que la soportada.
    #[error("versión de preset {0} no soportada (actualiza Sinte)")]
    UnsupportedVersion(u64),
    /// Falta el objeto `params`.
    #[error("el preset no tiene parámetros")]
    MissingParams,
    /// La referencia al sample de un preset del sampler no es válida (spec 014).
    #[error("referencia de sample no válida: {0}")]
    InvalidSample(&'static str),
    /// Error de E/S (solo la categoría).
    #[error("error de archivo: {0}")]
    Io(String),
}

impl PresetError {
    fn io(error: &std::io::Error) -> Self {
        Self::Io(error.kind().to_string())
    }
}
