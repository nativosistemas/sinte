//! Presets de fábrica de la voz (data-model de la spec 022): Init, Tenor, Soprano y Susurro.

use super::format::SingerPreset;
use sinte_core::singer::SingerParamId as P;

/// Cambios de un preset de fábrica respecto de Init.
struct FactoryPreset {
    name: &'static str,
    changes: &'static [(P, f32)],
}

impl FactoryPreset {
    fn build(&self) -> SingerPreset {
        let mut preset = SingerPreset::defaults(self.name);
        for (id, value) in self.changes {
            preset.set(*id, *value);
        }
        preset
    }
}

const FACTORY: [FactoryPreset; 4] = [
    FactoryPreset {
        name: "Init",
        changes: &[],
    },
    FactoryPreset {
        name: "Tenor",
        changes: &[(P::Tension, 0.6), (P::Vibrato, 35.0), (P::ReverbMix, 0.2)],
    },
    FactoryPreset {
        name: "Soprano",
        changes: &[
            (P::Formant, 0.18),
            (P::Tension, 0.55),
            (P::Vibrato, 45.0),
            (P::VibRate, 5.8),
            (P::ReverbMix, 0.25),
        ],
    },
    FactoryPreset {
        name: "Susurro",
        changes: &[(P::Breath, 1.0), (P::Vibrato, 0.0), (P::Portamento, 30.0)],
    },
];

/// Preset de fábrica por nombre.
pub fn singer_factory(name: &str) -> Option<SingerPreset> {
    FACTORY
        .iter()
        .find(|p| p.name == name)
        .map(FactoryPreset::build)
}

/// Nombres de los presets de fábrica, en orden.
pub fn singer_factory_names() -> impl Iterator<Item = &'static str> {
    FACTORY.iter().map(|p| p.name)
}

/// Todos los presets de fábrica, en orden.
pub fn singer_factory_presets() -> Vec<SingerPreset> {
    FACTORY.iter().map(FactoryPreset::build).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::singer::format::{singer_from_json, singer_to_json};

    #[test]
    fn four_presets_that_round_trip() {
        let names: Vec<_> = singer_factory_names().collect();
        assert_eq!(names, ["Init", "Tenor", "Soprano", "Susurro"]);
        for preset in singer_factory_presets() {
            let back = singer_from_json(&singer_to_json(&preset)).unwrap();
            assert_eq!(back.preset, preset);
        }
        let soprano = singer_factory("Soprano").unwrap();
        assert!((soprano.get(P::Formant) - 0.18).abs() < 1e-6);
        assert!((singer_factory("Susurro").unwrap().get(P::Breath) - 1.0).abs() < 1e-6);
        assert!(singer_factory("Barítono").is_none());
    }
}
