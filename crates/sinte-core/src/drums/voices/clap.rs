//! CLAP: ruido por paso banda con `CLAP_BURSTS` ráfagas separadas SPREAD ms y una cola (R7).

use super::{ExpDecay, Hit, Voice, decay_coefficient, svf_coefficients};
use crate::constants::CLAP_BURSTS;
use crate::filter::{Svf, SvfCoefficients};
use crate::frame::SampleRate;
use crate::noise::Noise;

/// Q del paso banda.
const CLAP_Q: f32 = 2.0;
/// Fracción de SPREAD en la que cada ráfaga cae 60 dB.
const BURST_DECAY_FRACTION: f32 = 0.8;
/// Ganancia de compensación del paso banda.
const CLAP_GAIN: f32 = 1.4;

/// Voz de palmada.
#[derive(Debug, Clone, Copy)]
pub struct Clap {
    filter: Svf,
    coefficients: SvfCoefficients,
    burst_level: f32,
    burst_coef: f32,
    tail: ExpDecay,
    spread_samples: u32,
    position: u32,
    gain: f32,
}

impl Clap {
    /// Muestra en la que empieza la cola (la última ráfaga).
    fn tail_start(&self) -> u32 {
        let last = u32::try_from(CLAP_BURSTS.saturating_sub(1)).unwrap_or(0);
        self.spread_samples.saturating_mul(last)
    }

    fn envelope(&mut self) -> f32 {
        let position = self.position;
        self.position = self.position.saturating_add(1);
        if position >= self.tail_start() {
            return self.tail.next_sample();
        }
        if position.is_multiple_of(self.spread_samples.max(1)) {
            self.burst_level = 1.0;
        }
        let level = self.burst_level;
        self.burst_level *= self.burst_coef;
        level
    }
}

impl Voice for Clap {
    fn silent() -> Self {
        Self {
            filter: Svf::default(),
            coefficients: SvfCoefficients::new(0.0, 1.0),
            burst_level: 0.0,
            burst_coef: 0.0,
            tail: ExpDecay::default(),
            spread_samples: 1,
            position: u32::MAX,
            gain: 0.0,
        }
    }

    fn trigger(&mut self, hit: &Hit, sample_rate: SampleRate) {
        let spread_ms = hit.extra.max(1.0);
        *self = Self {
            filter: Svf::default(),
            coefficients: svf_coefficients(hit.shape, CLAP_Q, sample_rate),
            burst_level: 1.0,
            burst_coef: decay_coefficient(spread_ms * BURST_DECAY_FRACTION, sample_rate),
            tail: ExpDecay::new(1.0, hit.decay_ms, sample_rate),
            spread_samples: sample_rate.samples_for_ms(spread_ms),
            position: 0,
            gain: hit.gain,
        };
    }

    fn next(&mut self, noise: &mut Noise, _sample_rate: SampleRate) -> f32 {
        let env = self.envelope();
        let x = self
            .filter
            .process(noise.next_bipolar(), &self.coefficients)
            .band;
        x * env * CLAP_GAIN * self.gain
    }

    fn is_idle(&self) -> bool {
        self.position >= self.tail_start() && self.tail.is_silent()
    }
}

#[cfg(test)]
mod tests {
    use super::super::test_support::*;
    use crate::drums::track::Track;

    #[test]
    fn has_separate_bursts_before_the_tail() {
        let hit = default_hit(Track::Clap);
        let out = render(Track::Clap, &hit, 2_000);
        // Ráfagas cada 10 ms (480 muestras): justo antes de la 2.ª, la 1.ª ya ha caído.
        let early = out
            .get(20..120)
            .map_or(0.0, |s| s.iter().fold(0.0, |m, x| f32::max(m, x.abs())));
        let gap = out
            .get(430..478)
            .map_or(0.0, |s| s.iter().fold(0.0, |m, x| f32::max(m, x.abs())));
        assert!(early > gap * 3.0, "ráfaga {early} frente a hueco {gap}");
    }
}
