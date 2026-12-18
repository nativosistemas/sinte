//! Sinte Voz (spec 022): presets de la voz y partituras con letra. Los presets de usuario se
//! guardan en la subcarpeta [`SINGER_SUBDIR`] del directorio de presets de Sinte.

pub mod bank;
pub mod factory;
pub mod format;
pub mod log;
pub mod score;

pub use factory::{singer_factory, singer_factory_names, singer_factory_presets};
pub use format::{
    BankRef, SINGER_FORMAT_ID, SingerFormat, SingerPreset, singer_from_json, singer_from_value,
    singer_to_json,
};
pub use log::{LyricOrigin, analyze_logged, parse_and_analyze_logged};
pub use score::{DecodedScore, SCORE_FORMAT_ID, Score, ScoreError, ScoreNote, ScoreSound};

use crate::library::PresetLibraryOf;
use std::path::Path;

/// Subcarpeta de los presets de la voz dentro del directorio de presets.
pub const SINGER_SUBDIR: &str = "voz";

/// Biblioteca de presets de usuario de la voz.
pub type SingerLibrary = PresetLibraryOf<SingerFormat>;

/// Biblioteca de la voz dentro del directorio de presets `presets_dir`.
pub fn singer_library(presets_dir: &Path) -> SingerLibrary {
    SingerLibrary::new(presets_dir.join(SINGER_SUBDIR))
}

/// Preset de la voz por nombre: primero el de usuario de `library`, si no el de fábrica.
///
/// # Errors
/// [`crate::PresetError::NotFound`] o el error de lectura del preset de usuario.
pub fn find_singer_preset(
    library: Option<&SingerLibrary>,
    name: &str,
) -> Result<crate::DecodedOf<SingerPreset>, crate::PresetError> {
    if let Some(library) = library
        && library.exists(name)
    {
        return library.load(name);
    }
    singer_factory(name)
        .map(|preset| crate::DecodedOf {
            preset,
            warnings: Vec::new(),
        })
        .ok_or(crate::PresetError::NotFound)
}
