//! Parámetros de «Sinte Drums» tal como los ve el DAW (`contracts/plugin.md`): id estable
//! (= `DrumParamId::index()`), nombre largo en inglés y módulo. El valor y el texto usan las
//! mismas conversiones que Sinte ([`crate::params`]).

use sinte_core::drums::DrumParamId;

/// Nombres largos, por índice.
static NAMES: [&str; DrumParamId::COUNT] = [
    "Kick Level",
    "Kick Pan",
    "Kick Mute",
    "Kick Solo",
    "Snare Level",
    "Snare Pan",
    "Snare Mute",
    "Snare Solo",
    "Clap Level",
    "Clap Pan",
    "Clap Mute",
    "Clap Solo",
    "Closed Hat Level",
    "Closed Hat Pan",
    "Closed Hat Mute",
    "Closed Hat Solo",
    "Open Hat Level",
    "Open Hat Pan",
    "Open Hat Mute",
    "Open Hat Solo",
    "Low Tom Level",
    "Low Tom Pan",
    "Low Tom Mute",
    "Low Tom Solo",
    "High Tom Level",
    "High Tom Pan",
    "High Tom Mute",
    "High Tom Solo",
    "Rim Level",
    "Rim Pan",
    "Rim Mute",
    "Rim Solo",
    "Kick Tune",
    "Kick Decay",
    "Kick Punch",
    "Kick Drive",
    "Snare Tune",
    "Snare Decay",
    "Snare Snappy",
    "Snare Tone",
    "Clap Decay",
    "Clap Tone",
    "Clap Spread",
    "Closed Hat Tune",
    "Closed Hat Decay",
    "Closed Hat Tone",
    "Open Hat Tune",
    "Open Hat Decay",
    "Open Hat Tone",
    "Low Tom Tune",
    "Low Tom Decay",
    "High Tom Tune",
    "High Tom Decay",
    "Rim Tune",
    "Rim Decay",
    "Rim Tone",
    "Sequencer On",
    "Tempo",
    "Swing",
    "Accent",
    "Pattern",
    "Volume",
];

/// Módulo de cada parámetro, por índice.
static MODULES: [&str; DrumParamId::COUNT] = [
    "Kick",
    "Kick",
    "Kick",
    "Kick",
    "Snare",
    "Snare",
    "Snare",
    "Snare",
    "Clap",
    "Clap",
    "Clap",
    "Clap",
    "Closed Hat",
    "Closed Hat",
    "Closed Hat",
    "Closed Hat",
    "Open Hat",
    "Open Hat",
    "Open Hat",
    "Open Hat",
    "Low Tom",
    "Low Tom",
    "Low Tom",
    "Low Tom",
    "High Tom",
    "High Tom",
    "High Tom",
    "High Tom",
    "Rim",
    "Rim",
    "Rim",
    "Rim",
    "Kick",
    "Kick",
    "Kick",
    "Kick",
    "Snare",
    "Snare",
    "Snare",
    "Snare",
    "Clap",
    "Clap",
    "Clap",
    "Closed Hat",
    "Closed Hat",
    "Closed Hat",
    "Open Hat",
    "Open Hat",
    "Open Hat",
    "Low Tom",
    "Low Tom",
    "High Tom",
    "High Tom",
    "Rim",
    "Rim",
    "Rim",
    "Sequencer",
    "Sequencer",
    "Sequencer",
    "Sequencer",
    "Sequencer",
    "Output",
];

/// Identificador CLAP/VST3: el índice estable (los nuevos se añaden al final).
pub fn host_id(id: DrumParamId) -> u32 {
    u32::try_from(id.index()).unwrap_or(u32::MAX)
}

/// Parámetro de un identificador del anfitrión (desconocido ⇒ `None`).
pub fn from_host_id(raw: u32) -> Option<DrumParamId> {
    DrumParamId::ALL.get(usize::try_from(raw).ok()?).copied()
}

/// Parámetro por posición en la lista que ve el anfitrión.
pub fn at_index(index: u32) -> Option<DrumParamId> {
    from_host_id(index)
}

/// Nombre largo en inglés.
pub fn host_name(id: DrumParamId) -> &'static str {
    NAMES.get(id.index()).copied().unwrap_or_default()
}

/// Módulo (pista, Sequencer u Output).
pub fn module(id: DrumParamId) -> &'static str {
    MODULES.get(id.index()).copied().unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::params::{from_host, host_value_to_text, text_to_host_value, to_host};
    use std::collections::HashSet;

    #[test]
    fn ids_names_and_modules_are_stable_and_unique() {
        let names: HashSet<_> = DrumParamId::ALL.iter().map(|id| host_name(*id)).collect();
        assert_eq!(names.len(), DrumParamId::COUNT);
        for id in DrumParamId::ALL {
            assert_eq!(from_host_id(host_id(id)), Some(id));
            assert_ne!(module(id), "");
        }
        assert_eq!(host_name(DrumParamId::KickTune), "Kick Tune");
        assert_eq!(module(DrumParamId::OpenHatDecay), "Open Hat");
        assert_eq!(module(DrumParamId::Tempo), "Sequencer");
        assert_eq!(from_host_id(62), None);
    }

    #[test]
    fn every_displayed_text_parses_back() {
        for id in DrumParamId::ALL {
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
                // Ida y vuelta del texto mostrado (FR-803): el valor leído se muestra igual.
                let again = text_to_host_value(id, &text)
                    .and_then(|h| host_value_to_text(id, h))
                    .unwrap_or_default();
                assert_eq!(again, text, "{id:?}");
            }
        }
        assert!(text_to_host_value(DrumParamId::Tempo, "98 BPM").is_some());
    }
}
