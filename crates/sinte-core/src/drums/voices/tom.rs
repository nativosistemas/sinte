//! Toms: seno con barrido de una octava hasta TUNE en `TOM_SWEEP_MS` y caída exponencial (R7).

use super::{ExpDecay, Hit, Sine, Voice, increment};
use crate::constants::TOM_SWEEP_MS;
use crate::frame::SampleRate;
use crate::noise::Noise;
use crate::phase::scale_increment;

/// Voz de tom.
#[derive(Debug, Clone, Copy, Default)]
pub struct Tom {
    sine: Sine,
    amp: ExpDecay,
    tune_inc: u32,
    sweep: f32,
    sweep_step: f32,
    gain: f32,
}

impl Voice for Tom {
    fn silent() -> Self {
        Self::default()
    }

    fn trigger(&mut self, hit: &Hit, sample_rate: SampleRate) {
        let sweep_samples = sample_rate.samples_for_ms(TOM_SWEEP_MS);
        #[allow(clippy::cast_precision_loss)]
        let sweep_step = 1.0 / sweep_samples as f32;
        *self = Self {
            sine: Sine::default(),
            amp: ExpDecay::new(1.0, hit.decay_ms, sample_rate),
            tune_inc: increment(hit.tune, sample_rate),
            sweep: 1.0,
            sweep_step,
            gain: hit.gain,
        };
    }

    fn next(&mut self, _noise: &mut Noise, _sample_rate: SampleRate) -> f32 {
        let inc = if self.sweep > 0.0 {
            scale_increment(self.tune_inc, self.sweep.exp2())
        } else {
            self.tune_inc
        };
        self.sweep = (self.sweep - self.sweep_step).max(0.0);
        self.sine.next_with(inc) * self.amp.next_sample() * self.gain
    }

    fn is_idle(&self) -> bool {
        self.amp.is_silent()
    }
}
