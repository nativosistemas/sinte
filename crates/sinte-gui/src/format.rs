//! Formato de valores de parámetros con su unidad (FR-015).

use sinte_core::{ParamKind, ParamSpecOf, ParamTable, Unit};

/// Valor por debajo del cual el volumen se muestra como −∞ dB.
const SILENCE_GAIN: f32 = 1e-5;
/// Zona muerta del panorama mostrada como centro.
const PAN_CENTER_DEADZONE: f32 = 0.005;

/// Texto del valor de un parámetro con su unidad.
pub fn format_value<Id: ParamTable>(spec: &ParamSpecOf<Id>, value: f32) -> String {
    match spec.kind {
        ParamKind::Toggle => {
            return if value >= 0.5 {
                "On".into()
            } else {
                "Off".into()
            };
        }
        ParamKind::Choice => return choice_label(spec.id, value).into(),
        ParamKind::Continuous | ParamKind::Stepped => {}
    }
    match spec.unit {
        Unit::None => format!("{value:.2}"),
        Unit::Semitones => format_signed(value, 0, "st"),
        // Profundidades (sin signo, p. ej. VIBRATO) frente a desviaciones (FINE, DETUNE).
        Unit::Cents if spec.min >= 0.0 => format!("{value:.0} ct"),
        Unit::Cents => format_signed(value, 0, "ct"),
        Unit::Percent => format!("{:.0} %", value * 100.0),
        Unit::Decibels => format_db(value),
        Unit::Pan => format_pan(value),
        Unit::Milliseconds => format_ms(value),
        Unit::Hertz => format_hz(value),
        Unit::Bpm => format!("{value:.1} BPM"),
        Unit::Note => format_note(value),
    }
}

/// Nombre de la nota más cercana a `value` («C4»), o el número si no es una nota.
fn format_note(value: f32) -> String {
    (0..=sinte_core::Note::MAX)
        .find(|n| (f32::from(*n) - value).abs() < 0.5)
        .and_then(sinte_core::Note::new)
        .map_or_else(|| format!("{value:.0}"), sinte_core::Note::name)
}

fn format_signed(value: f32, decimals: usize, unit: &str) -> String {
    let rounded = format!("{value:.decimals$}");
    if rounded
        .trim_start_matches('-')
        .chars()
        .all(|c| c == '0' || c == '.')
    {
        format!("0 {unit}")
    } else {
        format!("{value:+.decimals$} {unit}")
    }
}

fn format_db(gain: f32) -> String {
    if gain <= SILENCE_GAIN {
        "-∞ dB".into()
    } else {
        format!("{:.1} dB", 20.0 * gain.log10())
    }
}

fn format_ms(ms: f32) -> String {
    if ms < 1_000.0 {
        format!("{ms:.0} ms")
    } else {
        format!("{:.2} s", ms / 1_000.0)
    }
}

fn format_hz(hz: f32) -> String {
    if hz < 10.0 {
        format!("{hz:.2} Hz")
    } else if hz < 100.0 {
        format!("{hz:.1} Hz")
    } else if hz < 1_000.0 {
        format!("{hz:.0} Hz")
    } else if hz < 10_000.0 {
        format!("{:.2} kHz", hz / 1_000.0)
    } else {
        format!("{:.1} kHz", hz / 1_000.0)
    }
}

fn format_pan(pan: f32) -> String {
    if pan.abs() < PAN_CENTER_DEADZONE {
        "C".into()
    } else if pan < 0.0 {
        format!("L{:.0}", -pan * 100.0)
    } else {
        format!("R{:.0}", pan * 100.0)
    }
}

/// Etiqueta de la opción más cercana a `value` (`?` si no existe).
fn choice_label<Id: ParamTable>(id: Id, value: f32) -> &'static str {
    if !(value.is_finite() && value > -0.5 && value < 255.5) {
        return "?";
    }
    // `value` está en (-0.5, 255.5) ⇒ el redondeo cabe en `u8`.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let index = value.round() as u8;
    id.choice_label(index).unwrap_or("?")
}

#[cfg(test)]
mod tests {
    use super::*;
    use sinte_core::ParamId;

    fn f(id: ParamId, v: f32) -> String {
        format_value(id.spec(), v)
    }

    #[test]
    fn semitones_and_cents() {
        assert_eq!(f(ParamId::Coarse, 12.0), "+12 st");
        assert_eq!(f(ParamId::Coarse, -7.0), "-7 st");
        assert_eq!(f(ParamId::Coarse, 0.0), "0 st");
        assert_eq!(f(ParamId::Fine, 25.4), "+25 ct");
        assert_eq!(f(ParamId::Detune, -0.2), "0 ct");
    }

    #[test]
    fn notes_show_their_name() {
        use sinte_core::sampler::SamplerParamId;
        let root = SamplerParamId::Root.spec();
        assert_eq!(format_value(root, 60.0), "C4");
        assert_eq!(format_value(root, 61.2), "C#4");
        assert_eq!(format_value(root, 0.0), "C-1");
    }

    #[test]
    fn percent_db_pan() {
        assert_eq!(f(ParamId::PhaseOffset, 0.25), "25 %");
        assert_eq!(f(ParamId::Volume, 1.0), "0.0 dB");
        assert_eq!(f(ParamId::Volume, 0.5), "-6.0 dB");
        assert_eq!(f(ParamId::Volume, 0.0), "-∞ dB");
        assert_eq!(f(ParamId::Release, 30.0), "30 ms");
        assert_eq!(f(ParamId::Attack, 5.0), "5 ms");
        assert_eq!(f(ParamId::Release, 387.4), "387 ms");
        assert_eq!(f(ParamId::Release, 2_500.0), "2.50 s");
        assert_eq!(f(ParamId::Pan, 0.0), "C");
        assert_eq!(f(ParamId::Pan, -0.5), "L50");
        assert_eq!(f(ParamId::Pan, 1.0), "R100");
    }

    #[test]
    fn toggles_and_choices() {
        assert_eq!(f(ParamId::Invert, 1.0), "On");
        assert_eq!(f(ParamId::Invert, 0.0), "Off");
        assert_eq!(f(ParamId::Waveform, 4.0), "Saw");
        assert_eq!(f(ParamId::Waveform, 9.0), "?");
        assert_eq!(f(ParamId::FilterType, 0.0), "LP");
        assert_eq!(f(ParamId::FilterType, 2.0), "HP");
        assert_eq!(f(ParamId::Cutoff, 440.4), "440 Hz");
        assert_eq!(f(ParamId::Cutoff, 1_250.0), "1.25 kHz");
        assert_eq!(f(ParamId::Cutoff, 20_000.0), "20.0 kHz");
        assert_eq!(f(ParamId::FilterEnvAmount, -0.5), "-50 %");
        assert_eq!(f(ParamId::LfoWave, 4.0), "S&H");
        assert_eq!(f(ParamId::ChorusMode, 3.0), "I+II");
        assert_eq!(f(ParamId::LfoRate, 0.05), "0.05 Hz");
        assert_eq!(f(ParamId::LfoRate, 12.5), "12.5 Hz");
        assert_eq!(f(ParamId::LfoPitch, 50.0), "50 ct");
    }
}
