//! Fase en punto fijo Q0.32 (Principio II).
//!
//! Un ciclo completo corresponde a 2³²; el desborde de `wrapping_add` implementa la vuelta de ciclo.

use crate::constants::{MAX_PLAYBACK_RATIO, MIN_PLAYBACK_RATIO};

/// 2³² como `f64`.
const PHASE_SCALE: f64 = 4_294_967_296.0;
/// 2⁻²⁴: convierte los 24 bits altos de la fase a `[0, 1)`.
const UNIT_SCALE_24: f32 = 1.0 / 16_777_216.0;

/// Fase Q0.32.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Phase(pub u32);

impl Phase {
    /// Avanza la fase `increment` unidades con vuelta de ciclo.
    #[must_use]
    pub const fn advanced(self, increment: u32) -> Self {
        Self(self.0.wrapping_add(increment))
    }

    /// Suma un desfase con vuelta de ciclo.
    #[must_use]
    pub const fn offset(self, offset: u32) -> Self {
        Self(self.0.wrapping_add(offset))
    }

    /// Fase normalizada en `[0, 1)`. Usa los 24 bits altos (exactos en la mantisa de `f32`),
    /// por lo que el resultado nunca es `1.0`.
    pub fn to_unit(self) -> f32 {
        // Conversión exacta: el valor cabe en 24 bits.
        #[allow(clippy::cast_precision_loss)]
        let high = (self.0 >> 8) as f32;
        high * UNIT_SCALE_24
    }
}

/// Convierte una fracción de ciclo a unidades Q0.32. La parte entera se descarta
/// (1.0 ciclo ≡ 0). Valores no finitos devuelven 0.
pub fn cycles_to_phase(cycles: f32) -> u32 {
    if !cycles.is_finite() {
        return 0;
    }
    let frac = f64::from(cycles).rem_euclid(1.0);
    // frac ∈ [0, 1) ⇒ frac·2³² ∈ [0, 2³²); el `min` protege del redondeo al borde.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let units = (frac * PHASE_SCALE).round().min(PHASE_SCALE - 1.0) as u32;
    units
}

/// Incremento de fase por muestra para `frequency_hz` a `sample_rate_hz` (único cast auditado
/// de frecuencia a Q0.32). La frecuencia debe estar ya saturada por debajo de Nyquist.
pub fn increment_for(frequency_hz: f64, sample_rate_hz: f64) -> u32 {
    if !(frequency_hz.is_finite() && sample_rate_hz.is_finite()) || sample_rate_hz <= 0.0 {
        return 0;
    }
    let ratio = (frequency_hz / sample_rate_hz).clamp(0.0, 0.5);
    // ratio ∈ [0, 0.5] ⇒ resultado ∈ [0, 2³¹].
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let inc = (ratio * PHASE_SCALE).round() as u32;
    inc
}

/// Incremento `base` multiplicado por `ratio` (barridos de tono de la caja de ritmos, spec
/// 009): sin división por muestra. Satura a medio ciclo (Nyquist); `ratio` no finito o
/// negativo da 0.
pub fn scale_increment(base: u32, ratio: f32) -> u32 {
    if !(ratio.is_finite() && ratio > 0.0) {
        return 0;
    }
    let scaled = (f64::from(base) * f64::from(ratio))
        .round()
        .min(PHASE_SCALE / 2.0);
    // `scaled ∈ [0, 2³¹]`.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let scaled = scaled as u32;
    scaled
}

/// Incremento normalizado (`[0, 0.5]`) a partir de un incremento Q0.32, para `PolyBLEP`.
pub fn increment_to_unit(increment: u32) -> f32 {
    #[allow(clippy::cast_possible_truncation)]
    let dt = (f64::from(increment) / PHASE_SCALE) as f32;
    dt
}

/// Posición en un sample, Q32.32: el frame entero en los 32 bits altos y la fracción en los
/// bajos (spec 014, research R5). No da la vuelta: al llegar al final satura.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct SamplePos(pub u64);

impl SamplePos {
    /// Posición al principio del frame `frame`.
    pub const fn from_frame(frame: u32) -> Self {
        // u32 → u64 no pierde nada (`u64::from` no es `const`).
        #[allow(clippy::cast_lossless)]
        let frame = frame as u64;
        Self(frame << 32)
    }

    /// Avanza `increment` unidades Q32.32; satura en `u64::MAX`.
    #[must_use]
    pub const fn advanced(self, increment: u64) -> Self {
        Self(self.0.saturating_add(increment))
    }

    /// Retrocede `frames` frames enteros (conserva la fracción); satura en 0.
    #[must_use]
    pub const fn retreated(self, frames: u32) -> Self {
        Self(self.0.saturating_sub(Self::from_frame(frames).0))
    }

    /// La misma fracción en el frame `frame`.
    #[must_use]
    pub const fn at_frame(self, frame: u32) -> Self {
        Self(Self::from_frame(frame).0 | (self.0 & 0xFFFF_FFFF))
    }

    /// Avance dentro del tramo `[from, from + len)`, en `[0, 1]` (0 antes, 1 después). Con
    /// `len = 0` vale 1.
    pub fn progress(self, from: u32, len: u32) -> f32 {
        if len == 0 {
            return 1.0;
        }
        let done = self.0.saturating_sub(Self::from_frame(from).0);
        // Cociente en `f64`: `done` y `len · 2³²` caben con la precisión necesaria (< 2⁵³ en
        // todo sample admitido), y el resultado está en `[0, 1]`.
        #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
        let t = (done as f64 / (f64::from(len) * PHASE_SCALE)).min(1.0) as f32;
        t
    }

    /// Frame entero de la posición.
    pub fn frame(self) -> usize {
        usize::try_from(self.0 >> 32).unwrap_or(usize::MAX)
    }

    /// Fracción entre este frame y el siguiente, en `[0, 1)`. Usa los 24 bits altos de la
    /// parte fraccionaria (exactos en la mantisa de `f32`).
    pub fn fraction(self) -> f32 {
        let high = (self.0 >> 8) & 0x00FF_FFFF;
        // Conversión exacta: el valor cabe en 24 bits.
        #[allow(clippy::cast_precision_loss)]
        let high = high as f32;
        high * UNIT_SCALE_24
    }
}

/// Incremento Q32.32 por muestra para una relación de velocidad de reproducción. La relación se
/// satura a `[MIN_PLAYBACK_RATIO, MAX_PLAYBACK_RATIO]`; un valor no finito da 0.
pub fn sample_increment(ratio: f64) -> u64 {
    if !ratio.is_finite() {
        return 0;
    }
    let ratio = ratio.clamp(MIN_PLAYBACK_RATIO, MAX_PLAYBACK_RATIO);
    // ratio ∈ [2⁻¹⁰, 2⁶] ⇒ resultado ∈ [2²², 2³⁸], dentro de `u64`.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let inc = (ratio * PHASE_SCALE).round() as u64;
    inc
}

/// Fracción `0..=1` que ocupa el frame `frame` en un sample de `frames` frames (inversa de
/// [`fraction_to_frame`]; para dibujar las marcas). Con `frames = 0` vale 0.
pub fn frame_to_fraction(frame: u32, frames: u32) -> f32 {
    if frames == 0 {
        return 0.0;
    }
    // Cociente en `[0, 1]` (frame ≤ frames en todo uso); `f32` basta para dibujar.
    #[allow(clippy::cast_possible_truncation)]
    let fraction = (f64::from(frame.min(frames)) / f64::from(frames)) as f32;
    fraction
}

/// Frame que corresponde a una fracción `0..=1` de un sample de `frames` frames:
/// `round(fraction × frames)`, con la fracción saturada a `[0, 1]`. No finito ⇒ 0.
pub fn fraction_to_frame(fraction: f32, frames: u32) -> u32 {
    if !fraction.is_finite() {
        return 0;
    }
    let value = (f64::from(fraction.clamp(0.0, 1.0)) * f64::from(frames)).round();
    // value ∈ [0, frames] ⇒ cabe en `u32`.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let value = value as u32;
    value
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sample_increment_unit_and_double_speed() {
        assert_eq!(sample_increment(1.0), 1 << 32);
        assert_eq!(sample_increment(2.0), 2 << 32);
        assert_eq!(sample_increment(0.5), 1 << 31);
    }

    #[test]
    fn sample_increment_saturates_and_rejects_non_finite() {
        assert_eq!(sample_increment(MIN_PLAYBACK_RATIO / 4.0), 1 << 22);
        assert_eq!(sample_increment(-3.0), 1 << 22);
        assert_eq!(sample_increment(MAX_PLAYBACK_RATIO * 2.0), 1 << 38);
        assert_eq!(sample_increment(f64::NAN), 0);
        assert_eq!(sample_increment(f64::INFINITY), 0);
        assert_eq!(sample_increment(f64::NEG_INFINITY), 0);
    }

    #[test]
    fn sample_pos_advanced_saturates() {
        let pos = SamplePos(u64::MAX - 1).advanced(10);
        assert_eq!(pos, SamplePos(u64::MAX));
        assert_eq!(SamplePos::default().advanced(5), SamplePos(5));
    }

    #[test]
    fn sample_pos_frame_and_fraction_round_trip() {
        for frame in [0_u32, 1, 63, 48_000, u32::MAX] {
            for quarter in 0..4_u64 {
                let pos = SamplePos::from_frame(frame).advanced(quarter << 30);
                assert_eq!(pos.frame(), usize::try_from(frame).unwrap_or(usize::MAX));
                #[allow(clippy::cast_precision_loss)]
                let expected = quarter as f32 / 4.0;
                assert!(
                    (pos.fraction() - expected).abs() < 1e-6,
                    "{frame} {quarter}"
                );
            }
        }
        let pos = SamplePos::from_frame(10).advanced(1 << 31);
        assert_eq!(pos.retreated(4), SamplePos::from_frame(6).advanced(1 << 31));
        assert_eq!(pos.retreated(40), SamplePos(0));
        assert_eq!(pos.at_frame(3), SamplePos::from_frame(3).advanced(1 << 31));
        assert!((pos.progress(10, 2) - 0.25).abs() < 1e-6);
        assert!(pos.progress(20, 2).abs() < 1e-6);
        assert!((pos.progress(0, 4) - 1.0).abs() < 1e-6);
        assert!((pos.progress(10, 0) - 1.0).abs() < 1e-6);
        assert!((frame_to_fraction(250, 1_000) - 0.25).abs() < 1e-6);
        assert!((frame_to_fraction(2_000, 1_000) - 1.0).abs() < 1e-6);
        assert!(frame_to_fraction(5, 0).abs() < 1e-6);
        assert_eq!(
            fraction_to_frame(frame_to_fraction(48_123, 96_000), 96_000),
            48_123
        );
        let almost = SamplePos((7 << 32) | 0xFFFF_FFFF);
        assert_eq!(almost.frame(), 7);
        assert!(almost.fraction() < 1.0);
        assert!(almost.fraction() > 0.99);
    }

    #[test]
    fn fraction_to_frame_rounds_and_saturates() {
        assert_eq!(fraction_to_frame(0.0, 1000), 0);
        assert_eq!(fraction_to_frame(1.0, 1000), 1000);
        assert_eq!(fraction_to_frame(0.5, 1001), 501);
        assert_eq!(fraction_to_frame(0.25, 1000), 250);
        assert_eq!(fraction_to_frame(-1.0, 1000), 0);
        assert_eq!(fraction_to_frame(2.0, 1000), 1000);
        assert_eq!(fraction_to_frame(f32::NAN, 1000), 0);
        assert_eq!(fraction_to_frame(f32::INFINITY, 1000), 0);
        assert_eq!(fraction_to_frame(1.0, u32::MAX), u32::MAX);
    }

    #[test]
    fn wraps_around_at_full_cycle() {
        let p = Phase(u32::MAX).advanced(1);
        assert_eq!(p, Phase(0));
    }

    #[test]
    fn to_unit_is_in_half_open_range() {
        assert_eq!(Phase(0).to_unit(), 0.0);
        assert!(Phase(u32::MAX).to_unit() < 1.0);
        assert!((Phase(1 << 31).to_unit() - 0.5).abs() < 1e-7);
    }

    #[test]
    fn cycles_to_phase_handles_bounds() {
        assert_eq!(cycles_to_phase(0.0), 0);
        assert_eq!(cycles_to_phase(0.5), 1 << 31);
        assert_eq!(cycles_to_phase(1.0), 0);
        assert_eq!(cycles_to_phase(-0.25), 3 << 30);
        assert_eq!(cycles_to_phase(f32::NAN), 0);
    }

    #[test]
    fn increment_matches_frequency() {
        let inc = increment_for(480.0, 48_000.0);
        // 480/48000 = 0.01 ciclos por muestra.
        let expected = (0.01 * PHASE_SCALE).round();
        assert!((f64::from(inc) - expected).abs() <= 1.0);
        assert!((increment_to_unit(inc) - 0.01).abs() < 1e-6);
    }

    #[test]
    fn increment_is_safe_for_invalid_input() {
        assert_eq!(increment_for(f64::NAN, 48_000.0), 0);
        assert_eq!(increment_for(100.0, 0.0), 0);
        assert_eq!(increment_for(1e9, 48_000.0), 1 << 31);
    }

    #[test]
    fn one_cycle_returns_to_start() {
        let inc = increment_for(1_000.0, 48_000.0);
        let mut p = Phase(0);
        for _ in 0..48 {
            p = p.advanced(inc);
        }
        // Tras 48 muestras a 1 kHz/48 kHz se completa un ciclo (error de redondeo mínimo).
        let err = p.0.min(p.0.wrapping_neg());
        assert!(err < 64, "error de fase {err}");
    }

    #[test]
    fn scaled_increments_saturate_at_nyquist() {
        let base = increment_for(100.0, 48_000.0);
        let doubled = scale_increment(base, 2.0);
        assert!(
            doubled.abs_diff(increment_for(200.0, 48_000.0)) <= 1,
            "redondeo de 1 LSB"
        );
        assert_eq!(scale_increment(base, 1e9), 1 << 31);
        assert_eq!(scale_increment(base, f32::NAN), 0);
        assert_eq!(scale_increment(base, -1.0), 0);
    }
}
