//! Parámetros de «Sinte Sampler» tal como los ve el DAW (`contracts/plugin.md`): id estable
//! (= `SamplerParamId::index()`), nombre largo en inglés y módulo. El valor y el texto usan las
//! mismas conversiones que Sinte ([`crate::params`]).

use sinte_core::sampler::SamplerParamId;

/// Nombre largo y módulo, por índice.
static INFO: [(&str, &str); SamplerParamId::COUNT] = [
    ("Root Note", "Playback"),
    ("Transpose", "Playback"),
    ("Fine Tune", "Playback"),
    ("Sample Start", "Playback"),
    ("Sample End", "Playback"),
    ("Play Mode", "Playback"),
    ("Loop Start", "Playback"),
    ("Loop End", "Playback"),
    ("Loop Crossfade", "Playback"),
    ("Amp Attack", "Amp"),
    ("Amp Decay", "Amp"),
    ("Amp Sustain", "Amp"),
    ("Amp Release", "Amp"),
    ("Velocity Sensitivity", "Amp"),
    ("Filter Type", "Filter"),
    ("Filter Cutoff", "Filter"),
    ("Filter Resonance", "Filter"),
    ("Filter Env Amount", "Filter"),
    ("Filter Key Tracking", "Filter"),
    ("Filter Attack", "Filter"),
    ("Filter Decay", "Filter"),
    ("Filter Sustain", "Filter"),
    ("Filter Release", "Filter"),
    ("Chorus Mode", "Effects"),
    ("Delay Time", "Effects"),
    ("Delay Feedback", "Effects"),
    ("Delay Mix", "Effects"),
    ("Reverb Size", "Effects"),
    ("Reverb Damping", "Effects"),
    ("Reverb Mix", "Effects"),
    ("Volume", "Output"),
    ("Pan", "Output"),
];

/// Identificador CLAP/VST3: el índice estable (los nuevos se añaden al final).
pub fn host_id(id: SamplerParamId) -> u32 {
    u32::try_from(id.index()).unwrap_or(u32::MAX)
}

/// Parámetro de un identificador del anfitrión (desconocido ⇒ `None`).
pub fn from_host_id(raw: u32) -> Option<SamplerParamId> {
    SamplerParamId::ALL.get(usize::try_from(raw).ok()?).copied()
}

/// Parámetro por posición en la lista que ve el anfitrión.
pub fn at_index(index: u32) -> Option<SamplerParamId> {
    from_host_id(index)
}

/// Nombre largo en inglés.
pub fn host_name(id: SamplerParamId) -> &'static str {
    INFO.get(id.index()).map(|i| i.0).unwrap_or_default()
}

/// Módulo (Playback, Amp, Filter, Effects u Output).
pub fn module(id: SamplerParamId) -> &'static str {
    INFO.get(id.index()).map(|i| i.1).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::params::{from_host, host_value_to_text, text_to_host_value, to_host};
    use std::collections::HashSet;

    #[test]
    fn ids_names_and_modules_are_stable_and_unique() {
        let names: HashSet<_> = SamplerParamId::ALL
            .iter()
            .map(|id| host_name(*id))
            .collect();
        assert_eq!(names.len(), SamplerParamId::COUNT);
        let modules = ["Playback", "Amp", "Filter", "Effects", "Output"];
        for id in SamplerParamId::ALL {
            assert_eq!(from_host_id(host_id(id)), Some(id));
            assert!(modules.contains(&module(id)), "{id:?}");
        }
        assert_eq!(host_name(SamplerParamId::LoopEnd), "Loop End");
        assert_eq!(module(SamplerParamId::Crossfade), "Playback");
        assert_eq!(module(SamplerParamId::Velocity), "Amp");
        assert_eq!(module(SamplerParamId::Pan), "Output");
        assert_eq!(from_host_id(32), None);
    }

    #[test]
    fn every_displayed_text_parses_back() {
        for id in SamplerParamId::ALL {
            for host in [0.0, 0.25, 0.5, 1.0] {
                let host = if crate::params::is_stepped(id) {
                    let (min, max, _) = crate::params::host_range(id);
                    min + (max - min) * host
                } else {
                    host
                };
                let Some(value) = from_host(id, host) else {
                    continue;
                };
                let text = host_value_to_text(id, to_host(id, value)).unwrap_or_default();
                let again = text_to_host_value(id, &text)
                    .and_then(|h| host_value_to_text(id, h))
                    .unwrap_or_default();
                assert_eq!(again, text, "{id:?}");
            }
        }
        assert!(text_to_host_value(SamplerParamId::Root, "C4").is_some());
    }
}
