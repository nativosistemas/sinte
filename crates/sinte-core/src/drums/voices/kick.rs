//! KICK: seno con barrido de tono exponencial y caída de amplitud (research R7).

use super::{ExpDecay, Hit, Sine, Voice, increment};
use crate::constants::KICK_PITCH_ENV_MS;
use crate::filter::soft_saturate;
use crate::frame::SampleRate;
use crate::noise::Noise;
use crate::phase::scale_increment;

/// Octavas del barrido con PUNCH al 100 %.
const PUNCH_OCTAVES: f32 = 4.0;
/// Ganancia de DRIVE al 100 % (antes de la saturación).
const MAX_DRIVE_GAIN: f32 = 8.0;

/// Voz de bombo.
#[derive(Debug, Clone, Copy, Default)]
pub struct Kick {
    sine: Sine,
    amp: ExpDecay,
    pitch_env: ExpDecay,
    tune_inc: u32,
    punch_octaves: f32,
    drive_gain: f32,
    gain: f32,
}

impl Voice for Kick {
    fn silent() -> Self {
        Self::default()
    }

    fn trigger(&mut self, hit: &Hit, sample_rate: SampleRate) {
        *self = Self {
            sine: Sine::default(),
            amp: ExpDecay::new(1.0, hit.decay_ms, sample_rate),
            // Constante de tiempo de KICK_PITCH_ENV_MS: −60 dB en ~6,9 τ.
            pitch_env: ExpDecay::new(1.0, KICK_PITCH_ENV_MS * 6.9, sample_rate),
            tune_inc: increment(hit.tune, sample_rate),
            punch_octaves: hit.shape * PUNCH_OCTAVES,
            drive_gain: 1.0 + hit.extra * (MAX_DRIVE_GAIN - 1.0),
            gain: hit.gain,
        };
    }

    fn next(&mut self, _noise: &mut Noise, _sample_rate: SampleRate) -> f32 {
        let ratio = (self.punch_octaves * self.pitch_env.next_sample()).exp2();
        let x = self.sine.next_with(scale_increment(self.tune_inc, ratio)) * self.amp.next_sample();
        let shaped = if self.drive_gain > 1.0 {
            soft_saturate(x * self.drive_gain)
        } else {
            x
        };
        shaped * self.gain
    }

    fn is_idle(&self) -> bool {
        self.amp.is_silent()
    }
}

#[cfg(test)]
mod tests {
    use super::super::test_support::*;
    use crate::drums::track::Track;

    #[test]
    fn starts_at_zero_phase_without_click() {
        let out = render(Track::Kick, &default_hit(Track::Kick), 4);
        assert!(out.first().is_some_and(|x| x.abs() < 1e-6));
        assert!(out.get(1).is_some_and(|x| *x > 0.0));
    }
}
