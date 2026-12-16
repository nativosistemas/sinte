//! Presets de fábrica (FR-406): embebidos en el binario y de solo lectura. Cada uno se
//! define como cambios sobre los valores por defecto.

use crate::format::Preset;
use sinte_core::ParamId::{
    self, Attack, ChorusMode, Coarse, Cutoff, Decay, DelayFeedback, DelayMix, DelayTime, Detune,
    FilterAttack, FilterDecay, FilterEnvAmount, FilterRelease, FilterSustain, KeyTrack, LfoAmp,
    LfoFilter, LfoPitch, LfoPwm, LfoRate, LfoWave, PluckTone, PulseWidth, Release, Resonance,
    ReverbMix, ReverbSize, StereoPhase, SubLevel, Sustain, VoiceMode, Volume, Waveform,
};

// Índices de las elecciones (ver `Waveform`, `LfoWave`, `VoiceMode`).
const TRIANGLE: f32 = 1.0;
const SQUARE: f32 = 2.0;
const PULSE: f32 = 3.0;
const SAW: f32 = 4.0;
const SAW_PULSE: f32 = 6.0;
const PLUCK: f32 = 7.0;
const MONO: f32 = 0.0;
const POLY: f32 = 1.0;
const LFO_SINE: f32 = 0.0;
const LFO_TRIANGLE: f32 = 1.0;
const LFO_SAMPLE_HOLD: f32 = 4.0;
const CHORUS_II: f32 = 2.0;

/// Definición de un preset de fábrica.
struct FactoryPreset {
    name: &'static str,
    changes: &'static [(ParamId, f32)],
}

const FACTORY: [FactoryPreset; 10] = [
    FactoryPreset {
        name: "Init",
        changes: &[],
    },
    FactoryPreset {
        name: "Pluck Bass",
        changes: &[
            (Waveform, SAW),
            (VoiceMode, MONO),
            (Coarse, -12.0),
            (Cutoff, 180.0),
            (Resonance, 0.35),
            (FilterEnvAmount, 0.55),
            (FilterDecay, 220.0),
            (FilterSustain, 0.0),
            (KeyTrack, 0.5),
            (Decay, 400.0),
            (Sustain, 0.6),
            (Release, 120.0),
        ],
    },
    FactoryPreset {
        name: "Acid Line",
        changes: &[
            (Waveform, SAW),
            (VoiceMode, MONO),
            (Cutoff, 300.0),
            (Resonance, 0.85),
            (FilterEnvAmount, 0.6),
            (FilterDecay, 180.0),
            (FilterSustain, 0.0),
            (Release, 60.0),
        ],
    },
    FactoryPreset {
        name: "Wobble",
        changes: &[
            (Waveform, SAW),
            (VoiceMode, MONO),
            (Coarse, -12.0),
            (Detune, 12.0),
            (Cutoff, 160.0),
            (Resonance, 0.6),
            (LfoWave, LFO_SINE),
            (LfoRate, 3.0),
            (LfoFilter, 0.55),
            (Release, 150.0),
        ],
    },
    FactoryPreset {
        name: "Warm Pad",
        changes: &[
            (Waveform, SAW),
            (VoiceMode, POLY),
            (Detune, 18.0),
            (StereoPhase, 0.25),
            (Attack, 600.0),
            (Decay, 1_500.0),
            (Sustain, 0.8),
            (Release, 1_800.0),
            (Cutoff, 900.0),
            (Resonance, 0.15),
            (FilterEnvAmount, 0.25),
            (FilterAttack, 900.0),
            (FilterDecay, 2_000.0),
            (FilterSustain, 0.5),
            (FilterRelease, 1_800.0),
            (LfoWave, LFO_TRIANGLE),
            (LfoRate, 0.3),
            (LfoFilter, 0.15),
            (Volume, 0.7),
            (DelayTime, 450.0),
            (DelayFeedback, 0.4),
            (DelayMix, 0.15),
            (ReverbSize, 0.85),
            (ReverbMix, 0.35),
        ],
    },
    FactoryPreset {
        name: "Vibrato Lead",
        changes: &[
            (Waveform, PULSE),
            (VoiceMode, MONO),
            (Cutoff, 3_000.0),
            (Resonance, 0.2),
            (Attack, 20.0),
            (Release, 200.0),
            (LfoWave, LFO_SINE),
            (LfoRate, 5.5),
            (LfoPitch, 20.0),
            (DelayTime, 375.0),
            (DelayFeedback, 0.35),
            (DelayMix, 0.25),
            (ReverbMix, 0.15),
        ],
    },
    FactoryPreset {
        name: "Tremolo Keys",
        changes: &[
            (Waveform, TRIANGLE),
            (VoiceMode, POLY),
            (Decay, 900.0),
            (Sustain, 0.4),
            (Release, 500.0),
            (Cutoff, 2_500.0),
            (LfoWave, LFO_SINE),
            (LfoRate, 4.0),
            (LfoAmp, 0.5),
            (ReverbSize, 0.6),
            (ReverbMix, 0.25),
        ],
    },
    FactoryPreset {
        name: "Random Bleeps",
        changes: &[
            (Waveform, SQUARE),
            (VoiceMode, POLY),
            (Cutoff, 600.0),
            (Resonance, 0.75),
            (LfoWave, LFO_SAMPLE_HOLD),
            (LfoRate, 8.0),
            (LfoFilter, 0.7),
            (Release, 200.0),
            (DelayTime, 250.0),
            (DelayFeedback, 0.5),
            (DelayMix, 0.3),
        ],
    },
    FactoryPreset {
        name: "Juno Strings",
        changes: &[
            (Waveform, SAW_PULSE),
            (VoiceMode, POLY),
            (PulseWidth, 0.4),
            (SubLevel, 0.35),
            (LfoWave, LFO_TRIANGLE),
            (LfoRate, 0.6),
            (LfoPwm, 0.7),
            (Cutoff, 2_800.0),
            (Resonance, 0.15),
            (KeyTrack, 0.3),
            (Attack, 350.0),
            (Release, 1_200.0),
            (ChorusMode, CHORUS_II),
            (ReverbSize, 0.7),
            (ReverbMix, 0.2),
            (Volume, 0.7),
        ],
    },
    // Spec 021: cuerda pulsada brillante, acordes, un poco de sala.
    FactoryPreset {
        name: "Acoustic Guitar",
        changes: &[
            (Waveform, PLUCK),
            (VoiceMode, POLY),
            (PluckTone, 0.75),
            (Release, 400.0),
            (ReverbSize, 0.4),
            (ReverbMix, 0.15),
            (Volume, 0.7),
        ],
    },
];

fn build(def: &FactoryPreset) -> Preset {
    let mut preset = Preset::defaults(def.name);
    for (id, value) in def.changes {
        preset.set(*id, *value);
    }
    preset
}

/// Todos los presets de fábrica, en orden de presentación.
pub fn factory_presets() -> Vec<Preset> {
    FACTORY.iter().map(build).collect()
}

/// Nombres de los presets de fábrica.
pub fn factory_names() -> impl Iterator<Item = &'static str> {
    FACTORY.iter().map(|def| def.name)
}

/// Preset de fábrica por nombre (exacto).
pub fn factory(name: &str) -> Option<Preset> {
    FACTORY.iter().find(|def| def.name == name).map(build)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::validate_name;
    use sinte_core::{Engine, Note, NoteEvent, ParamSource, ParamStore, SampleRate, StereoFrame};

    #[test]
    fn names_are_valid_and_unique_and_init_is_default() {
        let names: Vec<_> = factory_names().collect();
        for (i, name) in names.iter().enumerate() {
            assert_eq!(validate_name(name).as_deref(), Ok(*name));
            assert!(!names[i + 1..].contains(name), "{name} repetido");
        }
        assert_eq!(factory("Init"), Some(Preset::defaults("Init")));
        assert_eq!(factory("nope"), None);
    }

    #[test]
    fn every_factory_preset_sounds_and_stays_bounded() {
        let rate = SampleRate::for_render(48_000).unwrap();
        for preset in factory_presets() {
            let store = ParamStore::new();
            preset.apply(&store);
            let mut engine = Engine::new(rate, 1);
            engine.set_params_immediate(&store.snapshot());
            for n in [48, 55, 60] {
                engine.handle_event(NoteEvent::note_on(Note::new(n).unwrap(), 100));
            }
            let mut buf = vec![StereoFrame::SILENCE; 48_000];
            engine.render(&mut buf);
            let peak = buf
                .iter()
                .map(|f| f.l.abs().max(f.r.abs()))
                .fold(0.0, f32::max);
            assert!(buf.iter().all(|f| f.l.is_finite() && f.r.is_finite()));
            assert!(peak <= 1.0, "{}: {peak}", preset.name);
            assert!(peak > 0.02, "{} casi en silencio: {peak}", preset.name);
        }
    }
}
