//! Kits de la caja de ritmos (spec 009): formato `sinte-drums-kit` y kits de fábrica.
//! Se guardan en la subcarpeta [`DRUMS_SUBDIR`] del directorio de presets de Sinte.

pub mod factory;
pub mod format;

pub use factory::{drum_factory, drum_factory_kits, drum_factory_names};
pub use format::{DRUM_FORMAT_ID, DrumKit, DrumKitFormat, kit_from_json, kit_to_json};

use crate::library::PresetLibraryOf;
use std::path::Path;

/// Subcarpeta de los kits dentro del directorio de presets.
pub const DRUMS_SUBDIR: &str = "drums";

/// Biblioteca de kits de usuario.
pub type DrumKitLibrary = PresetLibraryOf<DrumKitFormat>;

/// Biblioteca de kits dentro del directorio de presets `presets_dir`.
pub fn drum_library(presets_dir: &Path) -> DrumKitLibrary {
    DrumKitLibrary::new(presets_dir.join(DRUMS_SUBDIR))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Preset, PresetError, PresetLibrary};

    #[test]
    fn kits_and_sinte_presets_live_apart() {
        let dir = tempfile::tempdir().unwrap_or_else(|_| unreachable!());
        let sinte = PresetLibrary::new(dir.path());
        let drums = drum_library(dir.path());
        sinte.save(&Preset::defaults("Bajo")).ok();
        let mut kit = DrumKit::defaults("Groove");
        kit.params.set(sinte_core::drums::DrumParamId::Tempo, 101.0);
        drums.save(&kit).ok();
        assert_eq!(sinte.list().ok(), Some(vec!["Bajo".to_owned()]));
        assert_eq!(drums.list().ok(), Some(vec!["Groove".to_owned()]));
        assert_eq!(drums.load("Groove").map(|d| d.preset).ok(), Some(kit));
        let sinte_file = dir.path().join("Bajo.json");
        assert_eq!(
            crate::load_path_as::<DrumKitFormat>(&sinte_file).err(),
            Some(PresetError::WrongFormat),
            "un preset de Sinte no es un kit"
        );
        let kit_file = dir.path().join(DRUMS_SUBDIR).join("Groove.json");
        assert_eq!(
            crate::load_path(&kit_file).err(),
            Some(PresetError::WrongFormat)
        );
    }
}
