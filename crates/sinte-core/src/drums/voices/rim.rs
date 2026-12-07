//! RIM SHOT: seno corto a TUNE + ráfaga de ruido de 2 ms por paso banda (TONE) (R7).

use super::{ExpDecay, Hit, Sine, Voice, increment, svf_coefficients};
use crate::filter::{Svf, SvfCoefficients};
use crate::frame::SampleRate;
use crate::noise::Noise;

/// Duración (−60 dB) de la ráfaga de ruido, en ms.
const CLICK_MS: f32 = 2.0;
/// Centro del paso banda con TONE = 0 / 1, en Hz.
const CLICK_MIN_HZ: f32 = 1_000.0;
const CLICK_MAX_HZ: f32 = 8_000.0;
/// Q del paso banda.
const CLICK_Q: f32 = 1.5;
/// Peso del clic frente al tono.
const CLICK_MIX: f32 = 0.6;

/// Voz de aro.
#[derive(Debug, Clone, Copy)]
pub struct Rim {
    sine: Sine,
    tone_env: ExpDecay,
    click_env: ExpDecay,
    filter: Svf,
    coefficients: SvfCoefficients,
    tune_inc: u32,
    gain: f32,
}

impl Voice for Rim {
    fn silent() -> Self {
        Self {
            sine: Sine::default(),
            tone_env: ExpDecay::default(),
            click_env: ExpDecay::default(),
            filter: Svf::default(),
            coefficients: SvfCoefficients::new(0.0, 1.0),
            tune_inc: 0,
            gain: 0.0,
        }
    }

    fn trigger(&mut self, hit: &Hit, sample_rate: SampleRate) {
        let center = CLICK_MIN_HZ * (CLICK_MAX_HZ / CLICK_MIN_HZ).powf(hit.shape.clamp(0.0, 1.0));
        *self = Self {
            sine: Sine::default(),
            tone_env: ExpDecay::new(1.0, hit.decay_ms, sample_rate),
            click_env: ExpDecay::new(1.0, CLICK_MS, sample_rate),
            filter: Svf::default(),
            coefficients: svf_coefficients(center, CLICK_Q, sample_rate),
            tune_inc: increment(hit.tune, sample_rate),
            gain: hit.gain,
        };
    }

    fn next(&mut self, noise: &mut Noise, _sample_rate: SampleRate) -> f32 {
        let tone = self.sine.next_with(self.tune_inc) * self.tone_env.next_sample();
        let click = self
            .filter
            .process(noise.next_bipolar(), &self.coefficients)
            .band
            * self.click_env.next_sample();
        (tone * (1.0 - CLICK_MIX) + click * CLICK_MIX) * self.gain
    }

    fn is_idle(&self) -> bool {
        self.tone_env.is_silent() && self.click_env.is_silent()
    }
}
