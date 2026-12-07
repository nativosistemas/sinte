//! SNARE: dos parciales senoidales + ruido por paso alto; SNAPPY mezcla tono y ruido (R7).

use super::{ExpDecay, Hit, Sine, Voice, increment, svf_coefficients};
use crate::filter::{Svf, SvfCoefficients};
use crate::frame::SampleRate;
use crate::noise::Noise;

/// Razón del segundo parcial respecto a TUNE.
const SECOND_PARTIAL: f32 = 1.62;
/// Corte del ruido con TONE = 0 / 1, en Hz (escala logarítmica entre ambos).
const NOISE_CUTOFF_MIN_HZ: f32 = 1_000.0;
const NOISE_CUTOFF_MAX_HZ: f32 = 12_000.0;
/// Fracción de DECAY que dura la parte tonal.
const TONE_DECAY_FRACTION: f32 = 0.5;
/// Q del paso alto del ruido.
const NOISE_Q: f32 = 0.7;

/// Voz de caja.
#[derive(Debug, Clone, Copy)]
pub struct Snare {
    low: Sine,
    high: Sine,
    tone_env: ExpDecay,
    noise_env: ExpDecay,
    filter: Svf,
    coefficients: SvfCoefficients,
    low_inc: u32,
    high_inc: u32,
    snappy: f32,
    gain: f32,
}

impl Voice for Snare {
    fn silent() -> Self {
        Self {
            low: Sine::default(),
            high: Sine::default(),
            tone_env: ExpDecay::default(),
            noise_env: ExpDecay::default(),
            filter: Svf::default(),
            coefficients: SvfCoefficients::new(0.0, 1.0),
            low_inc: 0,
            high_inc: 0,
            snappy: 0.0,
            gain: 0.0,
        }
    }

    fn trigger(&mut self, hit: &Hit, sample_rate: SampleRate) {
        let cutoff =
            NOISE_CUTOFF_MIN_HZ * (NOISE_CUTOFF_MAX_HZ / NOISE_CUTOFF_MIN_HZ).powf(hit.extra);
        *self = Self {
            low: Sine::default(),
            high: Sine::default(),
            tone_env: ExpDecay::new(1.0, hit.decay_ms * TONE_DECAY_FRACTION, sample_rate),
            noise_env: ExpDecay::new(1.0, hit.decay_ms, sample_rate),
            filter: Svf::default(),
            coefficients: svf_coefficients(cutoff, NOISE_Q, sample_rate),
            low_inc: increment(hit.tune, sample_rate),
            high_inc: increment(hit.tune * SECOND_PARTIAL, sample_rate),
            snappy: hit.shape.clamp(0.0, 1.0),
            gain: hit.gain,
        };
    }

    fn next(&mut self, noise: &mut Noise, _sample_rate: SampleRate) -> f32 {
        let low = self.low.next_with(self.low_inc);
        let high = self.high.next_with(self.high_inc);
        let tone = low.midpoint(high) * self.tone_env.next_sample();
        let rattle = self
            .filter
            .process(noise.next_bipolar(), &self.coefficients)
            .high
            * self.noise_env.next_sample();
        ((1.0 - self.snappy) * tone + self.snappy * rattle) * self.gain
    }

    fn is_idle(&self) -> bool {
        self.tone_env.is_silent() && self.noise_env.is_silent()
    }
}
