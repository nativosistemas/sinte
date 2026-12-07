//! Conversión de nota + desafinación a frecuencia.

use crate::constants::{
    A4_FREQUENCY_HZ, A4_MIDI_NOTE, CENTS_PER_SEMITONE, MAX_FREQUENCY_RATIO, MIN_FREQUENCY_HZ,
    SEMITONES_PER_OCTAVE,
};

/// Frecuencia en Hz de `note` desplazada `semitones` (puede ser fraccionario) y `cents`,
/// saturada a `[MIN_FREQUENCY_HZ, MAX_FREQUENCY_RATIO · sample_rate_hz]`.
pub fn frequency_hz(note: u8, semitones: f64, cents: f64, sample_rate_hz: f64) -> f64 {
    clamp_frequency(
        note_hz(note) * pitch_ratio(semitones, cents),
        sample_rate_hz,
    )
}

/// Frecuencia sin saturar de una nota MIDI (temperamento igual, A4 = 440 Hz).
pub fn note_hz(note: u8) -> f64 {
    A4_FREQUENCY_HZ * ((f64::from(note) - A4_MIDI_NOTE) / SEMITONES_PER_OCTAVE).exp2()
}

/// Factor de frecuencia de un desplazamiento de `semitones` + `cents`. Permite calcular la
/// afinación global una vez por muestra y aplicarla a todas las voces con un producto.
pub fn pitch_ratio(semitones: f64, cents: f64) -> f64 {
    ((semitones + cents / CENTS_PER_SEMITONE) / SEMITONES_PER_OCTAVE).exp2()
}

/// Satura una frecuencia a `[MIN_FREQUENCY_HZ, MAX_FREQUENCY_RATIO · sample_rate_hz]`; un
/// valor no finito toma `MIN_FREQUENCY_HZ`.
pub fn clamp_frequency(raw_hz: f64, sample_rate_hz: f64) -> f64 {
    let max = (MAX_FREQUENCY_RATIO * sample_rate_hz).max(MIN_FREQUENCY_HZ);
    if raw_hz.is_finite() {
        raw_hz.clamp(MIN_FREQUENCY_HZ, max)
    } else {
        MIN_FREQUENCY_HZ
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SR: f64 = 48_000.0;

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() / b < 1e-9
    }

    #[test]
    fn a4_is_440() {
        assert!(close(frequency_hz(69, 0.0, 0.0, SR), 440.0));
    }

    #[test]
    fn octave_up_doubles() {
        assert!(close(frequency_hz(69, 12.0, 0.0, SR), 880.0));
        assert!(close(frequency_hz(57, 0.0, 0.0, SR), 220.0));
    }

    #[test]
    fn hundred_cents_is_one_semitone() {
        assert!(close(
            frequency_hz(69, 0.0, 100.0, SR),
            frequency_hz(70, 0.0, 0.0, SR)
        ));
        assert!(close(
            frequency_hz(69, 0.0, 100.0, SR),
            466.163_761_518_089_9
        ));
    }

    #[test]
    fn clamps_below_nyquist() {
        let f = frequency_hz(127, 24.0, 100.0, SR);
        assert!(close(f, 0.45 * SR));
    }

    #[test]
    fn clamps_to_minimum() {
        assert!(close(frequency_hz(0, -100.0, 0.0, SR), MIN_FREQUENCY_HZ));
        assert!(close(frequency_hz(0, f64::NAN, 0.0, SR), MIN_FREQUENCY_HZ));
    }
}
