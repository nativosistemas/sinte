//! Samples y presets de fábrica del sampler (research R10). Los cuatro WAV van incrustados en
//! el binario (`include_bytes!`): suenan sin descargar nada. Los genera
//! `scripts/make-factory-samples.sh` con `sinte render`.

use super::format::SamplerPreset;
use super::loader::SampleRef;
use sinte_core::sampler::{PlayMode, SamplerParamId};

/// Sample de fábrica.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FactorySample {
    /// Seno puro (C4).
    Sine,
    /// Cuerda pulsada (C4).
    Pluck,
    /// Pad cálido (C4).
    Pad,
    /// Bajo de sierra filtrada (C2).
    Bass,
}

impl FactorySample {
    /// Todos, en orden.
    pub const ALL: [Self; 4] = [Self::Sine, Self::Pluck, Self::Pad, Self::Bass];

    /// Id estable en los presets.
    pub const fn id(self) -> &'static str {
        match self {
            Self::Sine => "sine",
            Self::Pluck => "pluck",
            Self::Pad => "pad",
            Self::Bass => "bass",
        }
    }

    /// Sample a partir de su id.
    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|s| s.id() == id)
    }

    /// Nombre que ve el usuario.
    pub const fn file_name(self) -> &'static str {
        match self {
            Self::Sine => "sine.wav",
            Self::Pluck => "pluck.wav",
            Self::Pad => "pad.wav",
            Self::Bass => "bass.wav",
        }
    }

    /// Bytes del WAV incrustado.
    pub const fn bytes(self) -> &'static [u8] {
        match self {
            Self::Sine => include_bytes!("../../../../assets/samples/sine.wav"),
            Self::Pluck => include_bytes!("../../../../assets/samples/pluck.wav"),
            Self::Pad => include_bytes!("../../../../assets/samples/pad.wav"),
            Self::Bass => include_bytes!("../../../../assets/samples/bass.wav"),
        }
    }
}

/// Definición de un preset de fábrica: cambios sobre los valores por defecto.
struct FactoryPreset {
    name: &'static str,
    sample: FactorySample,
    changes: &'static [(SamplerParamId, f32)],
}

/// Índice de `PlayMode::Loop` como valor del parámetro.
const LOOP: f32 = 1.0;
/// Paso bajo (índice 0 de `FilterType`).
const LOW_PASS: f32 = 0.0;

const FACTORY: [FactoryPreset; 4] = {
    use SamplerParamId as P;
    [
        FactoryPreset {
            name: "Init",
            sample: FactorySample::Sine,
            changes: &[],
        },
        FactoryPreset {
            name: "Pluck",
            sample: FactorySample::Pluck,
            changes: &[(P::Decay, 400.0), (P::Sustain, 0.6), (P::Release, 80.0)],
        },
        FactoryPreset {
            name: "Warm Pad",
            sample: FactorySample::Pad,
            changes: &[
                (P::Mode, LOOP),
                (P::LoopStart, 0.3),
                (P::LoopEnd, 0.8),
                (P::Crossfade, 0.2),
                (P::Attack, 400.0),
                (P::Release, 900.0),
                (P::FilterType, LOW_PASS),
                (P::Cutoff, 3_000.0),
                (P::ReverbMix, 0.25),
            ],
        },
        FactoryPreset {
            name: "Sub Bass",
            sample: FactorySample::Bass,
            changes: &[
                (P::Root, 36.0),
                (P::Mode, LOOP),
                (P::LoopStart, 0.2),
                (P::LoopEnd, 0.8),
                (P::Crossfade, 0.2),
                (P::FilterType, LOW_PASS),
                (P::Cutoff, 300.0),
                (P::FilterEnvAmount, 0.4),
                (P::FilterDecay, 300.0),
                (P::FilterSustain, 0.2),
            ],
        },
    ]
};

impl FactoryPreset {
    fn build(&self) -> SamplerPreset {
        let mut preset = SamplerPreset::defaults(self.name);
        preset.sample = SampleRef::Factory(self.sample);
        for (id, value) in self.changes {
            preset.set(*id, *value);
        }
        preset
    }
}

/// Presets de fábrica, en orden fijo.
pub fn sampler_factory_presets() -> Vec<SamplerPreset> {
    FACTORY.iter().map(FactoryPreset::build).collect()
}

/// Nombres de los presets de fábrica, en orden.
pub fn sampler_factory_names() -> impl Iterator<Item = &'static str> {
    FACTORY.iter().map(|p| p.name)
}

/// Preset de fábrica por nombre.
pub fn sampler_factory(name: &str) -> Option<SamplerPreset> {
    FACTORY
        .iter()
        .find(|p| p.name == name)
        .map(FactoryPreset::build)
}

/// Modo de reproducción de un preset (para los tests y la documentación).
pub fn mode_of(preset: &SamplerPreset) -> PlayMode {
    if preset.get(SamplerParamId::Mode) >= 0.5 {
        PlayMode::Loop
    } else {
        PlayMode::OneShot
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sampler::format::{sampler_from_json, sampler_to_json};
    use crate::sampler::wav::load_factory;
    use sinte_core::sampler::Channels;

    #[test]
    fn embedded_samples_decode_as_mono_48k_16_bit_up_to_3_s() {
        let mut total = 0;
        for sample in FactorySample::ALL {
            let buffer = load_factory(sample).unwrap();
            assert_eq!(buffer.channels(), Channels::Mono, "{sample:?}");
            assert_eq!(buffer.sample_rate_hz(), 48_000);
            assert!(buffer.frames() <= 3 * 48_000);
            let bytes = sample.bytes();
            assert_eq!(&bytes[34..36], &16_u16.to_le_bytes(), "16 bits");
            total += bytes.len();
            assert_eq!(FactorySample::from_id(sample.id()), Some(sample));
        }
        assert!(total <= 1024 * 1024, "{total} bytes");
        assert_eq!(FactorySample::from_id("drums"), None);
    }

    #[test]
    fn the_four_factory_presets_match_the_contract_table() {
        let expected = [
            ("Init", FactorySample::Sine, PlayMode::OneShot),
            ("Pluck", FactorySample::Pluck, PlayMode::OneShot),
            ("Warm Pad", FactorySample::Pad, PlayMode::Loop),
            ("Sub Bass", FactorySample::Bass, PlayMode::Loop),
        ];
        let presets = sampler_factory_presets();
        assert_eq!(presets.len(), expected.len());
        for (preset, (name, sample, mode)) in presets.iter().zip(expected) {
            assert_eq!(preset.name, name);
            assert_eq!(preset.sample, SampleRef::Factory(sample));
            assert_eq!(mode_of(preset), mode, "{name}");
            let back = sampler_from_json(&sampler_to_json(preset)).unwrap();
            assert_eq!(&back.preset, preset);
            assert_eq!(back.warnings, Vec::<String>::new());
        }
        assert_eq!(sampler_factory("Warm Pad"), Some(presets[2].clone()));
        assert!(sampler_factory("Wobble").is_none());
        let pad = &presets[2];
        assert!((pad.get(SamplerParamId::Crossfade) - 0.2).abs() < 1e-6);
        assert!(
            pad.get(SamplerParamId::Cutoff) < 20_000.0,
            "filtro paso bajo"
        );
        assert!(
            presets[1].get(SamplerParamId::Release) < 150.0,
            "release corto"
        );
    }
}
