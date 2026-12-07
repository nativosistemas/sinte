//! Clic del metrónomo (FR-1026): seno corto con caída exponencial, más agudo en el primer tiempo
//! del compás. Solo suena en la salida en vivo. RT.

use crate::constants::{
    METRONOME_ACCENT_HZ, METRONOME_BEAT_HZ, METRONOME_CLICK_MS, METRONOME_LEVEL,
};
use crate::frame::SampleRate;
use std::f32::consts::TAU;

/// Nivel relativo al que la caída se da por terminada.
const SILENCE: f32 = 1e-3;

/// Generador del clic.
#[derive(Debug, Clone, Copy)]
pub struct Metronome {
    sample_rate: f32,
    phase: f32,
    increment: f32,
    level: f32,
    decay: f32,
}

impl Metronome {
    /// Metrónomo en silencio.
    pub fn new(sample_rate: SampleRate) -> Self {
        let sr = sample_rate.as_f64();
        // Frecuencias de audio: `f64 → f32` sin pérdida relevante.
        #[allow(clippy::cast_possible_truncation)]
        let sample_rate = sr as f32;
        let frames = sample_rate * METRONOME_CLICK_MS / 1_000.0;
        Self {
            sample_rate,
            phase: 0.0,
            increment: 0.0,
            level: 0.0,
            decay: SILENCE.powf(1.0 / frames.max(1.0)),
        }
    }

    /// Dispara un clic (acento = primer tiempo del compás).
    pub fn trigger(&mut self, accent: bool) {
        let hz = if accent {
            METRONOME_ACCENT_HZ
        } else {
            METRONOME_BEAT_HZ
        };
        self.increment = hz / self.sample_rate;
        self.phase = 0.0;
        self.level = METRONOME_LEVEL;
    }

    /// `true` mientras suena.
    pub fn is_ringing(&self) -> bool {
        self.level > 0.0
    }

    /// Siguiente muestra (mono).
    pub fn next_sample(&mut self) -> f32 {
        if self.level <= 0.0 {
            return 0.0;
        }
        let out = (self.phase * TAU).sin() * self.level;
        self.phase = (self.phase + self.increment).fract();
        self.level *= self.decay;
        if self.level < SILENCE * METRONOME_LEVEL {
            self.level = 0.0;
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sr() -> SampleRate {
        SampleRate::for_render(48_000).unwrap_or_else(|_| unreachable!())
    }

    #[test]
    fn click_is_short_bounded_and_silent_after() {
        let mut m = Metronome::new(sr());
        assert!(m.next_sample().abs() < f32::EPSILON);
        m.trigger(true);
        let samples: Vec<f32> = (0..2_400).map(|_| m.next_sample()).collect();
        assert!(samples.iter().all(|x| x.abs() <= METRONOME_LEVEL));
        assert!(samples.iter().take(100).any(|x| x.abs() > 0.1));
        assert!(!m.is_ringing(), "dura ~25 ms");
    }

    #[test]
    fn accent_is_higher_pitched() {
        let crossings = |accent: bool| {
            let mut m = Metronome::new(sr());
            m.trigger(accent);
            let s: Vec<f32> = (0..480).map(|_| m.next_sample()).collect();
            s.windows(2).filter(|w| w[0] <= 0.0 && w[1] > 0.0).count()
        };
        assert!(crossings(true) > crossings(false));
    }
}
