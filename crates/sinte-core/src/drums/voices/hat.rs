//! Hats: `HAT_PARTIALS` cuadradas a razones metálicas + ruido por paso alto (R7).
//! El mismo tipo sirve para el cerrado y el abierto (cambian DECAY y el choke del motor).

use super::{ExpDecay, Hit, Sine, Voice, svf_coefficients};
use crate::constants::HAT_PARTIALS;
use crate::filter::{Svf, SvfCoefficients};
use crate::frame::SampleRate;
use crate::noise::Noise;
use crate::phase::increment_for;

/// Frecuencias metálicas base (inarmónicas), en Hz.
const PARTIAL_HZ: [f32; HAT_PARTIALS] = [205.3, 304.4, 369.6, 522.7, 540.0, 800.0];
/// Peso del ruido frente al metal.
const NOISE_MIX: f32 = 0.5;
/// Q del paso alto.
const HAT_Q: f32 = 0.8;
/// Ganancia de compensación del paso alto.
const HAT_GAIN: f32 = 0.6;

/// Voz de charles.
#[derive(Debug, Clone, Copy)]
pub struct Hat {
    partials: [Sine; HAT_PARTIALS],
    increments: [u32; HAT_PARTIALS],
    filter: Svf,
    coefficients: SvfCoefficients,
    amp: ExpDecay,
    gain: f32,
}

impl Voice for Hat {
    fn silent() -> Self {
        Self {
            partials: [Sine::default(); HAT_PARTIALS],
            increments: [0; HAT_PARTIALS],
            filter: Svf::default(),
            coefficients: SvfCoefficients::new(0.0, 1.0),
            amp: ExpDecay::default(),
            gain: 0.0,
        }
    }

    fn trigger(&mut self, hit: &Hit, sample_rate: SampleRate) {
        let ratio = (hit.tune / 12.0).exp2();
        *self = Self {
            partials: [Sine::default(); HAT_PARTIALS],
            increments: PARTIAL_HZ
                .map(|hz| increment_for(f64::from(hz * ratio), sample_rate.as_f64())),
            filter: Svf::default(),
            coefficients: svf_coefficients(hit.shape, HAT_Q, sample_rate),
            amp: ExpDecay::new(1.0, hit.decay_ms, sample_rate),
            gain: hit.gain,
        };
    }

    fn next(&mut self, noise: &mut Noise, _sample_rate: SampleRate) -> f32 {
        let mut metal = 0.0;
        for (osc, increment) in self.partials.iter_mut().zip(self.increments) {
            metal += if osc.phase().0 < 1 << 31 { 1.0 } else { -1.0 };
            osc.advance(increment);
        }
        #[allow(clippy::cast_precision_loss)]
        let metal = metal / HAT_PARTIALS as f32;
        let x = metal * (1.0 - NOISE_MIX) + noise.next_bipolar() * NOISE_MIX;
        self.filter.process(x, &self.coefficients).high
            * self.amp.next_sample()
            * HAT_GAIN
            * self.gain
    }

    fn is_idle(&self) -> bool {
        self.amp.is_silent()
    }
}
