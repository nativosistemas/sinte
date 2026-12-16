//! Parámetros tal como los ve el DAW: identificador estable, nombre, módulo, rango, texto
//! con unidad y conversión texto → valor. Funciones puras sobre [`ParamId`]; las de valor y
//! texto sirven para cualquier [`ParamTable`] (la caja de ritmos, spec 009).
//!
//! Valor del anfitrión (FR-803): los parámetros continuos se exponen normalizados `0..1`
//! con la misma curva que las perillas del panel (la automatización recorre el parámetro
//! igual que la mano); los discretos se exponen con su valor entero.

use sinte_core::{ParamId, ParamKind, ParamSpecOf, ParamTable, Unit};
use sinte_gui::format::format_value;

/// Ganancia que corresponde a un valor en decibelios.
fn db_to_gain(db: f32) -> f32 {
    10.0_f32.powf(db / 20.0)
}

/// `f64` del anfitrión → `f32` del motor. Único cast con pérdida del módulo: el valor se
/// sanea (rango del parámetro, no finitos) justo después.
fn to_f32(value: f64) -> f32 {
    #[allow(clippy::cast_possible_truncation)]
    let narrowed = value as f32;
    narrowed
}

/// Identificador CLAP/VST3 de un parámetro: su índice estable. Los parámetros nuevos se
/// añaden siempre al final de [`ParamId::ALL`], así los proyectos guardados siguen valiendo.
pub fn host_id(id: ParamId) -> u32 {
    // `ParamId::COUNT` cabe de sobra en `u32`.
    u32::try_from(id.index()).unwrap_or(u32::MAX)
}

/// Parámetro con ese identificador del anfitrión, si existe.
pub fn from_host_id(raw: u32) -> Option<ParamId> {
    ParamId::ALL.get(usize::try_from(raw).ok()?).copied()
}

/// Parámetro en la posición `index` de la lista del anfitrión.
pub fn at_index(index: u32) -> Option<ParamId> {
    from_host_id(index)
}

/// Nombre completo que muestra el DAW (las etiquetas del panel son abreviaturas).
pub const fn host_name(id: ParamId) -> &'static str {
    match id {
        ParamId::Waveform => "Waveform",
        ParamId::Invert => "Invert",
        ParamId::Coarse => "Coarse",
        ParamId::Fine => "Fine",
        ParamId::Detune => "Detune",
        ParamId::PhaseOffset => "Phase Offset",
        ParamId::StereoPhase => "Stereo Phase",
        ParamId::PhaseRand => "Phase Random",
        ParamId::Pan => "Pan",
        ParamId::Volume => "Volume",
        ParamId::Release => "Amp Release",
        ParamId::Attack => "Amp Attack",
        ParamId::Decay => "Amp Decay",
        ParamId::Sustain => "Amp Sustain",
        ParamId::FilterType => "Filter Type",
        ParamId::Cutoff => "Filter Cutoff",
        ParamId::Resonance => "Filter Resonance",
        ParamId::FilterEnvAmount => "Filter Env Amount",
        ParamId::KeyTrack => "Filter Key Track",
        ParamId::FilterAttack => "Filter Attack",
        ParamId::FilterDecay => "Filter Decay",
        ParamId::FilterSustain => "Filter Sustain",
        ParamId::FilterRelease => "Filter Release",
        ParamId::VoiceMode => "Polyphonic",
        ParamId::LfoWave => "LFO Wave",
        ParamId::LfoRate => "LFO Rate",
        ParamId::LfoPitch => "LFO Vibrato",
        ParamId::LfoAmp => "LFO Tremolo",
        ParamId::LfoFilter => "LFO Filter",
        ParamId::DelayTime => "Delay Time",
        ParamId::DelayFeedback => "Delay Feedback",
        ParamId::DelayMix => "Delay Mix",
        ParamId::ReverbSize => "Reverb Size",
        ParamId::ReverbDamp => "Reverb Damping",
        ParamId::ReverbMix => "Reverb Mix",
        ParamId::SubLevel => "Sub Level",
        ParamId::PulseWidth => "Pulse Width",
        ParamId::PluckTone => "Pluck Tone",
        ParamId::LfoPwm => "LFO PWM",
        ParamId::ChorusMode => "Chorus Mode",
    }
}

/// Módulo con el que el DAW agrupa el parámetro (los mismos módulos que el panel).
pub const fn module(id: ParamId) -> &'static str {
    match id {
        ParamId::Waveform
        | ParamId::Invert
        | ParamId::Coarse
        | ParamId::Fine
        | ParamId::Detune
        | ParamId::PhaseOffset
        | ParamId::StereoPhase
        | ParamId::PhaseRand
        | ParamId::SubLevel
        | ParamId::PulseWidth
        | ParamId::PluckTone => "Oscillator",
        ParamId::Pan | ParamId::Volume | ParamId::VoiceMode => "Output",
        ParamId::Release | ParamId::Attack | ParamId::Decay | ParamId::Sustain => "Amp",
        ParamId::FilterType
        | ParamId::Cutoff
        | ParamId::Resonance
        | ParamId::FilterEnvAmount
        | ParamId::KeyTrack
        | ParamId::FilterAttack
        | ParamId::FilterDecay
        | ParamId::FilterSustain
        | ParamId::FilterRelease => "Filter",
        ParamId::LfoWave
        | ParamId::LfoRate
        | ParamId::LfoPitch
        | ParamId::LfoAmp
        | ParamId::LfoFilter
        | ParamId::LfoPwm => "LFO",
        ParamId::DelayTime | ParamId::DelayFeedback | ParamId::DelayMix => "Delay",
        ParamId::ReverbSize | ParamId::ReverbDamp | ParamId::ReverbMix => "Reverb",
        ParamId::ChorusMode => "Chorus",
    }
}

/// `true` si el parámetro toma valores enteros (pasos, interruptor o lista).
pub fn is_stepped<Id: ParamTable>(id: Id) -> bool {
    id.spec().kind != ParamKind::Continuous
}

/// `true` si el parámetro es una lista de opciones con nombre.
pub fn is_enum<Id: ParamTable>(id: Id) -> bool {
    matches!(id.spec().kind, ParamKind::Choice | ParamKind::Toggle)
}

/// Rango `(mínimo, máximo, por defecto)` en valores del anfitrión.
pub fn host_range<Id: ParamTable>(id: Id) -> (f64, f64, f64) {
    let spec = id.spec();
    if is_stepped(id) {
        (
            f64::from(spec.min),
            f64::from(spec.max),
            f64::from(spec.default),
        )
    } else {
        (0.0, 1.0, to_host(id, spec.default))
    }
}

/// Valor del motor → valor del anfitrión.
pub fn to_host<Id: ParamTable>(id: Id, value: f32) -> f64 {
    if is_stepped(id) {
        f64::from(value)
    } else {
        f64::from(id.spec().normalize(value))
    }
}

/// Valor del anfitrión → valor del motor, saneado. `None` si no es finito.
pub fn from_host<Id: ParamTable>(id: Id, host: f64) -> Option<f32> {
    let spec = id.spec();
    let value = to_f32(host);
    if !value.is_finite() {
        return None;
    }
    let plain = if is_stepped(id) {
        value
    } else {
        spec.denormalize(value)
    };
    spec.sanitize(plain).ok()
}

/// Texto con unidad de un valor del anfitrión (el mismo formato que el panel).
pub fn host_value_to_text<Id: ParamTable>(id: Id, host: f64) -> Option<String> {
    Some(format_value(id.spec(), from_host(id, host)?))
}

/// Valor del anfitrión a partir de un texto escrito por el usuario en el DAW
/// («440 Hz», «1.2 kHz», «-6 dB», «50 %», «L30», «Saw», «On»…).
pub fn text_to_host_value<Id: ParamTable>(id: Id, text: &str) -> Option<f64> {
    let spec = id.spec();
    let text = text.trim();
    let plain = match spec.kind {
        ParamKind::Toggle | ParamKind::Choice => parse_option(spec, text)?,
        ParamKind::Continuous | ParamKind::Stepped => parse_quantity(spec.unit, text)?,
    };
    Some(to_host(id, spec.sanitize(plain).ok()?))
}

/// Opción de una lista: por su nombre (sin distinguir mayúsculas) o por su índice.
fn parse_option<Id: ParamTable>(spec: &ParamSpecOf<Id>, text: &str) -> Option<f32> {
    let mut index = spec.min;
    while index <= spec.max {
        if format_value(spec, index).eq_ignore_ascii_case(text) {
            return Some(index);
        }
        index += 1.0;
    }
    text.parse::<f32>().ok()
}

/// Separa el número inicial de un texto del resto (la unidad), en minúsculas.
fn split_number(text: &str) -> Option<(f32, String)> {
    let text = text.replace('−', "-").replace(',', ".");
    let end = text
        .char_indices()
        .find(|(i, c)| !(c.is_ascii_digit() || *c == '.' || (*i == 0 && matches!(c, '+' | '-'))))
        .map_or(text.len(), |(i, _)| i);
    let number = text.get(..end)?.parse::<f32>().ok()?;
    let unit = text.get(end..)?.trim().to_ascii_lowercase();
    Some((number, unit))
}

/// Cantidad con unidad opcional → valor del motor.
fn parse_quantity(unit: Unit, text: &str) -> Option<f32> {
    match unit {
        Unit::Pan => return parse_pan(text),
        Unit::Note if let Some(note) = sinte_core::Note::from_name(text) => {
            return Some(f32::from(note.value()));
        }
        Unit::Decibels if text.contains('∞') || text.to_ascii_lowercase().contains("inf") => {
            return Some(0.0);
        }
        _ => {}
    }
    let (number, suffix) = split_number(text)?;
    Some(match unit {
        Unit::Percent => number / 100.0,
        Unit::Decibels => db_to_gain(number),
        Unit::Milliseconds if suffix == "s" => number * 1_000.0,
        Unit::Hertz if suffix.starts_with('k') => number * 1_000.0,
        // «120 BPM», «120»: el número tal cual.
        _ => number,
    })
}

/// Panorama: «C», «L30», «R100» o un número de −100 a 100.
fn parse_pan(text: &str) -> Option<f32> {
    let lower = text.to_ascii_lowercase();
    if lower == "c" {
        return Some(0.0);
    }
    let (sign, rest) = match lower.chars().next()? {
        'l' => (-1.0, lower.get(1..)?),
        'r' => (1.0, lower.get(1..)?),
        _ => (1.0, lower.as_str()),
    };
    let (number, _) = split_number(rest.trim())?;
    Some(sign * number / 100.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn host_ids_are_unique_stable_and_reversible() {
        let ids: HashSet<u32> = ParamId::ALL.iter().map(|id| host_id(*id)).collect();
        assert_eq!(ids.len(), ParamId::COUNT);
        for id in ParamId::ALL {
            assert_eq!(from_host_id(host_id(id)), Some(id));
        }
        // Contrato con los proyectos guardados: estos números no cambian nunca.
        assert_eq!(host_id(ParamId::Waveform), 0);
        assert_eq!(host_id(ParamId::Cutoff), 15);
        assert_eq!(host_id(ParamId::ReverbMix), 34);
        assert_eq!(host_id(ParamId::ChorusMode), 38);
        assert_eq!(host_id(ParamId::PluckTone), 39);
        assert_eq!(from_host_id(40), None);
        assert_eq!(from_host_id(u32::MAX), None);
    }

    #[test]
    fn note_params_accept_names_and_numbers() {
        assert_eq!(parse_quantity(Unit::Note, "C4"), Some(60.0));
        assert_eq!(parse_quantity(Unit::Note, "a#3"), Some(58.0));
        assert_eq!(parse_quantity(Unit::Note, "64"), Some(64.0));
        assert_eq!(parse_quantity(Unit::Note, "H4"), None);
    }

    #[test]
    fn host_names_are_unique() {
        let names: HashSet<&str> = ParamId::ALL.iter().map(|id| host_name(*id)).collect();
        assert_eq!(names.len(), ParamId::COUNT);
    }

    #[test]
    fn continuous_params_are_normalized_and_discrete_are_plain() {
        assert_eq!(host_range(ParamId::Pan), (0.0, 1.0, 0.5));
        assert_eq!(host_range(ParamId::Coarse), (-24.0, 24.0, 0.0));
        assert_eq!(host_range(ParamId::Waveform), (0.0, 7.0, 0.0));
        // Curva logarítmica: el centro del recorrido del corte es la media geométrica.
        let mid = from_host(ParamId::Cutoff, 0.5).unwrap();
        assert!((mid - 632.455_5).abs() < 0.1, "{mid}");
    }

    #[test]
    fn host_values_round_trip() {
        for id in ParamId::ALL {
            let spec = id.spec();
            for step in 0..=20_u8 {
                let plain = spec
                    .sanitize(spec.min + (spec.max - spec.min) * f32::from(step) / 20.0)
                    .unwrap();
                let back = from_host(id, to_host(id, plain)).unwrap();
                let tolerance = 1e-4 * spec.max.abs().max(1.0);
                assert!(
                    (back - plain).abs() <= tolerance,
                    "{id:?}: {plain} → {back}"
                );
            }
        }
    }

    #[test]
    fn from_host_sanitizes() {
        assert_eq!(from_host(ParamId::Pan, f64::NAN), None);
        assert_eq!(from_host(ParamId::Pan, f64::INFINITY), None);
        assert_eq!(from_host(ParamId::Pan, 7.0), Some(1.0));
        assert_eq!(from_host(ParamId::Coarse, 3.4), Some(3.0));
        assert_eq!(from_host(ParamId::Waveform, 99.0), Some(7.0));
    }

    #[test]
    fn text_shows_the_unit() {
        let text = |id, plain| host_value_to_text(id, to_host(id, plain)).unwrap();
        assert_eq!(text(ParamId::Waveform, 4.0), "Saw");
        assert_eq!(text(ParamId::VoiceMode, 1.0), "On");
        assert_eq!(text(ParamId::Coarse, 7.0), "+7 st");
        assert_eq!(text(ParamId::Sustain, 0.5), "50 %");
        assert_eq!(text(ParamId::Pan, 0.0), "C");
    }

    #[test]
    fn every_displayed_text_parses_back_to_its_value() {
        for id in ParamId::ALL {
            let (min, max, _) = host_range(id);
            for step in 0..=20_u8 {
                let host = min + (max - min) * f64::from(step) / 20.0;
                let host = to_host(id, from_host(id, host).unwrap());
                let text = host_value_to_text(id, host).unwrap();
                let parsed = text_to_host_value(id, &text)
                    .unwrap_or_else(|| panic!("{id:?}: «{text}» no se pudo leer"));
                // El texto redondea: se admite el error de una cifra mostrada.
                assert!(
                    (parsed - host).abs() <= 0.02 * (max - min),
                    "{id:?}: «{text}» → {parsed}, esperado {host}"
                );
            }
        }
    }

    #[test]
    fn text_input_accepts_units_and_names() {
        let plain = |id, text: &str| from_host(id, text_to_host_value(id, text).unwrap()).unwrap();
        assert!((plain(ParamId::Cutoff, "1.2 kHz") - 1_200.0).abs() < 0.5);
        assert!((plain(ParamId::Cutoff, "440") - 440.0).abs() < 0.5);
        assert!((plain(ParamId::Attack, "1.5 s") - 1_500.0).abs() < 0.5);
        assert!((plain(ParamId::Attack, "250 ms") - 250.0).abs() < 0.5);
        assert!((plain(ParamId::Volume, "-6 dB") - 0.501).abs() < 1e-3);
        assert!(plain(ParamId::Volume, "-∞ dB").abs() < 1e-6);
        assert!((plain(ParamId::Pan, "L30") + 0.3).abs() < 1e-3);
        assert!((plain(ParamId::Pan, "r100") - 1.0).abs() < 1e-3);
        assert!((plain(ParamId::Sustain, "25%") - 0.25).abs() < 1e-3);
        assert!((plain(ParamId::Waveform, "saw") - 4.0).abs() < 1e-6);
        assert!((plain(ParamId::Invert, "ON") - 1.0).abs() < 1e-6);
        assert!((plain(ParamId::Coarse, "-12 st") + 12.0).abs() < 1e-6);
        // Fuera de rango: se satura; basura: se rechaza.
        assert!((plain(ParamId::Cutoff, "900 kHz") - 20_000.0).abs() < 0.5);
        assert_eq!(text_to_host_value(ParamId::Cutoff, "rápido"), None);
        assert_eq!(text_to_host_value(ParamId::Waveform, ""), None);
    }
}
