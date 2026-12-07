//! Tiempo musical del estudio (research R2): posiciones en *ticks* `u64`, 960 por negra y 4/4 fijo.
//! El paso de ticks a frames reutiliza el redondeo auditado del secuenciador de la caja; el paso
//! de frames a ticks tiene aquí su único cast auditado ([`ticks_at`]).

use crate::constants::{
    MAX_TEMPO_BPM, MIN_TEMPO_BPM, STUDIO_MAX_TICKS, TICKS_PER_BAR, TICKS_PER_BEAT,
};
use crate::frame::SampleRate;

/// Inicio del compás que contiene `tick`.
pub const fn bar_floor(tick: u64) -> u64 {
    tick - tick % TICKS_PER_BAR
}

/// Primer inicio de compás `≥ tick`, saturado al límite de la canción.
pub const fn bar_ceil(tick: u64) -> u64 {
    let floor = bar_floor(tick);
    let ceil = if floor == tick {
        tick
    } else {
        floor.saturating_add(TICKS_PER_BAR)
    };
    if ceil > STUDIO_MAX_TICKS {
        STUDIO_MAX_TICKS
    } else {
        ceil
    }
}

/// Negra más cercana a `tick` (la mitad exacta va hacia arriba).
pub const fn beat_round(tick: u64) -> u64 {
    let rest = tick % TICKS_PER_BEAT;
    if rest * 2 >= TICKS_PER_BEAT {
        tick - rest + TICKS_PER_BEAT
    } else {
        tick - rest
    }
}

/// Frames por tick a `bpm` (saturado a 40–300) y `sample_rate`.
pub fn frames_per_tick(bpm: f32, sample_rate: SampleRate) -> f64 {
    frames_per_beat(bpm, sample_rate) / ticks_per_beat_f64()
}

/// Frames por negra a `bpm` (saturado a 40–300) y `sample_rate`.
pub fn frames_per_beat(bpm: f32, sample_rate: SampleRate) -> f64 {
    let bpm = f64::from(bpm.clamp(MIN_TEMPO_BPM, MAX_TEMPO_BPM));
    sample_rate.as_f64() * 60.0 / bpm
}

/// `TICKS_PER_BEAT` como `f64` (960 es exacto en `f64`).
pub fn ticks_per_beat_f64() -> f64 {
    // 960 < 2⁵³: conversión exacta.
    #[allow(clippy::cast_precision_loss)]
    let ticks = TICKS_PER_BEAT as f64;
    ticks
}

/// Ticks (hacia abajo) que caben en `frames` frames. Único cast auditado del estudio
/// (Principio II): no finito o negativo ⇒ 0; satura en `u64::MAX`.
pub fn ticks_at(frames: f64, frames_per_tick: f64) -> u64 {
    let ticks = (frames / frames_per_tick).floor();
    if !ticks.is_finite() || ticks <= 0.0 {
        return 0;
    }
    // Finito y positivo; por encima de 2⁶⁴ satura (una canción no pasa de 2²¹ ticks).
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let ticks = ticks as u64;
    ticks
}

/// Posición visible: compás y tiempo, ambos desde 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Position {
    /// Compás (1…).
    pub bar: u64,
    /// Tiempo dentro del compás (1–4).
    pub beat: u64,
}

impl Position {
    /// Posición de `tick`.
    pub const fn of(tick: u64) -> Self {
        Self {
            bar: tick / TICKS_PER_BAR + 1,
            beat: (tick % TICKS_PER_BAR) / TICKS_PER_BEAT + 1,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sr() -> SampleRate {
        SampleRate::for_render(48_000).unwrap_or_else(|_| unreachable!())
    }

    #[test]
    fn bar_rounding() {
        assert_eq!(bar_floor(0), 0);
        assert_eq!(bar_floor(3_839), 0);
        assert_eq!(bar_floor(3_840), 3_840);
        assert_eq!(bar_ceil(0), 0);
        assert_eq!(bar_ceil(1), 3_840);
        assert_eq!(bar_ceil(3_840), 3_840);
        assert_eq!(bar_ceil(u64::MAX - 10), STUDIO_MAX_TICKS);
    }

    #[test]
    fn beat_rounding() {
        assert_eq!(beat_round(0), 0);
        assert_eq!(beat_round(479), 0);
        assert_eq!(beat_round(480), 960);
        assert_eq!(beat_round(1_500), 1_920);
    }

    #[test]
    fn tempo_conversions() {
        assert!((frames_per_beat(120.0, sr()) - 24_000.0).abs() < 1e-9);
        assert!((frames_per_tick(120.0, sr()) - 25.0).abs() < 1e-9);
        assert!(
            (frames_per_beat(1_000.0, sr()) - 9_600.0).abs() < 1e-9,
            "satura a 300"
        );
    }

    #[test]
    fn ticks_at_floors_and_rejects_garbage() {
        assert_eq!(ticks_at(0.0, 25.0), 0);
        assert_eq!(ticks_at(24.9, 25.0), 0);
        assert_eq!(ticks_at(25.0, 25.0), 1);
        assert_eq!(ticks_at(-5.0, 25.0), 0);
        assert_eq!(ticks_at(f64::NAN, 25.0), 0);
        assert_eq!(ticks_at(10.0, 0.0), 0, "infinito ⇒ 0");
    }

    #[test]
    fn positions() {
        assert_eq!(Position::of(0), Position { bar: 1, beat: 1 });
        assert_eq!(Position::of(959), Position { bar: 1, beat: 1 });
        assert_eq!(Position::of(960), Position { bar: 1, beat: 2 });
        assert_eq!(
            Position::of(3_840 * 2 + 960 * 3),
            Position { bar: 3, beat: 4 }
        );
    }
}
