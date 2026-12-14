//! Sinte Sampler (spec 014): lectura de WAV, carga en segundo plano y presets del sampler.
//! Los presets de usuario se guardan en la subcarpeta [`SAMPLER_SUBDIR`] del directorio de
//! presets de Sinte.

pub mod factory;
pub mod format;
pub mod loader;
pub mod overview;
pub mod wav;

pub use factory::{FactorySample, sampler_factory, sampler_factory_names, sampler_factory_presets};
pub use format::{
    SAMPLER_FORMAT_ID, SamplerFormat, SamplerPreset, sampler_from_json, sampler_to_json,
};

use crate::library::PresetLibraryOf;
use std::path::Path;

/// Subcarpeta de los presets del sampler dentro del directorio de presets.
pub const SAMPLER_SUBDIR: &str = "sampler";

/// Biblioteca de presets de usuario del sampler.
pub type SamplerLibrary = PresetLibraryOf<SamplerFormat>;

/// Biblioteca del sampler dentro del directorio de presets `presets_dir`.
pub fn sampler_library(presets_dir: &Path) -> SamplerLibrary {
    SamplerLibrary::new(presets_dir.join(SAMPLER_SUBDIR))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Preset, PresetError, PresetLibrary};

    #[test]
    fn sampler_presets_live_apart_from_sinte_and_drums() {
        let dir = tempfile::tempdir().unwrap_or_else(|_| unreachable!());
        let sinte = PresetLibrary::new(dir.path());
        let sampler = sampler_library(dir.path());
        sinte.save(&Preset::defaults("Bajo")).ok();
        let mut preset = SamplerPreset::defaults("Voz");
        preset.sample = loader::SampleRef::Factory(FactorySample::Pluck);
        sampler.save(&preset).ok();
        assert_eq!(sinte.list().ok(), Some(vec!["Bajo".to_owned()]));
        assert_eq!(sampler.list().ok(), Some(vec!["Voz".to_owned()]));
        assert_eq!(sampler.load("Voz").map(|d| d.preset).ok(), Some(preset));
        let sinte_file = dir.path().join("Bajo.json");
        assert_eq!(
            crate::load_path_as::<SamplerFormat>(&sinte_file).err(),
            Some(PresetError::WrongFormat)
        );
        let file = dir.path().join(SAMPLER_SUBDIR).join("Voz.json");
        assert_eq!(
            crate::load_path(&file).err(),
            Some(PresetError::WrongFormat)
        );
    }
}
