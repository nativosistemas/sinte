//! Fuente glotal KLGLOTT88 (Klatt y Klatt, 1990; research R3): derivada del flujo glotal con
//! cociente de apertura variable, inclinación espectral, aire, jitter y shimmer.
//!
//! RT-safe: sin reservas, sin locks y sin caminos de panic.

use crate::constants::{
    GLOTTAL_JITTER_RATIO, GLOTTAL_OQ_LAX, GLOTTAL_OQ_TENSE, GLOTTAL_SHIMMER_DB,
    GLOTTAL_TILT_LAX_HZ, GLOTTAL_TILT_TENSE_HZ, VOICE_MAX_HZ, VOICE_MIN_HZ,
};
use crate::frame::SampleRate;
use crate::noise::Noise;
use crate::phase::{Phase, increment_for, increment_to_unit};
use crate::polyblep::{poly_blep, wrap_unit};
use std::f64::consts::TAU;

/// Aire que sigue pasando con la glotis cerrada (fracción del de la fase abierta).
const CLOSED_PHASE_AIR: f32 = 0.3;

/// Cociente de apertura para una tensión `0..=1`.
pub fn open_quotient(tension: f32) -> f32 {
    let t = if tension.is_finite() {
        tension.clamp(0.0, 1.0)
    } else {
        0.5
    };
    GLOTTAL_OQ_LAX + (GLOTTAL_OQ_TENSE - GLOTTAL_OQ_LAX) * t
}

/// Coeficiente del paso bajo de un polo para un corte `hz` (inclinación espectral).
fn one_pole_coefficient(hz: f64, sample_rate: SampleRate) -> f32 {
    let a = (-TAU * hz / sample_rate.as_f64()).exp();
    // a ∈ (0, 1): cabe en f32.
    #[allow(clippy::cast_possible_truncation)]
    let a = a as f32;
    a
}

/// Una muestra de la fuente: la parte sonora y el aire, por separado.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct GlottalSample {
    /// Derivada del flujo glotal (pulso sonoro).
    pub voiced: f32,
    /// Ruido de aspiración modulado por la apertura.
    pub aspiration: f32,
}

/// Fuente glotal de una voz.
#[derive(Debug, Clone)]
pub struct GlottalSource {
    sample_rate: SampleRate,
    phase: Phase,
    f0_hz: f64,
    increment: u32,
    jitter: f64,
    shimmer: f32,
    tilt_coefficient: f32,
    tilt_state: f32,
    noise: Noise,
}

impl GlottalSource {
    /// Fuente en silencio a 220 Hz.
    pub fn new(sample_rate: SampleRate, seed: u64) -> Self {
        let mut source = Self {
            sample_rate,
            phase: Phase::default(),
            f0_hz: 220.0,
            increment: 0,
            jitter: 1.0,
            shimmer: 1.0,
            tilt_coefficient: 0.0,
            tilt_state: 0.0,
            noise: Noise::new(seed),
        };
        source.reset(seed);
        source
    }

    /// Vuelve al inicio del periodo y fija la semilla.
    pub fn reset(&mut self, seed: u64) {
        self.phase = Phase::default();
        self.noise = Noise::new(seed);
        self.jitter = 1.0;
        self.shimmer = 1.0;
        self.tilt_state = 0.0;
        self.set_tension(0.5);
        self.set_f0(self.f0_hz);
    }

    /// Fija la frecuencia fundamental, saturada a `[VOICE_MIN_HZ, VOICE_MAX_HZ]`.
    pub fn set_f0(&mut self, f0_hz: f64) {
        self.f0_hz = if f0_hz.is_finite() {
            f0_hz.clamp(VOICE_MIN_HZ, VOICE_MAX_HZ)
        } else {
            VOICE_MIN_HZ
        };
        self.increment = increment_for(self.f0_hz * self.jitter, self.sample_rate.as_f64());
    }

    /// Frecuencia fundamental actual (sin jitter).
    pub const fn f0_hz(&self) -> f64 {
        self.f0_hz
    }

    /// Fija la inclinación espectral según la tensión.
    pub fn set_tension(&mut self, tension: f32) {
        let t = f64::from(if tension.is_finite() {
            tension.clamp(0.0, 1.0)
        } else {
            0.5
        });
        let hz = GLOTTAL_TILT_LAX_HZ + (GLOTTAL_TILT_TENSE_HZ - GLOTTAL_TILT_LAX_HZ) * t;
        self.tilt_coefficient = one_pole_coefficient(hz, self.sample_rate);
    }

    /// Siguiente muestra con cociente de apertura `oq`.
    pub fn next(&mut self, oq: f32) -> GlottalSample {
        let t = self.phase.to_unit();
        let dt = increment_to_unit(self.increment);
        let oq = oq.clamp(GLOTTAL_OQ_TENSE, GLOTTAL_OQ_LAX);
        let open = t < oq;
        let naive = if open {
            let tau = t / oq;
            2.0 * tau - 3.0 * tau * tau
        } else {
            0.0
        };
        // Salto de −1 a 0 al cerrarse la glotis: la mitad del residuo de un salto de 2.
        let voiced = (naive + 0.5 * poly_blep(wrap_unit(t - oq + 1.0), dt)) * self.shimmer;
        let filtered =
            (1.0 - self.tilt_coefficient) * voiced + self.tilt_coefficient * self.tilt_state;
        self.tilt_state = if filtered.is_finite() { filtered } else { 0.0 };
        let air = if open { 1.0 } else { CLOSED_PHASE_AIR };
        let aspiration = self.noise.next_bipolar() * air;
        let previous = self.phase;
        self.phase = self.phase.advanced(self.increment);
        if self.phase.0 < previous.0 {
            self.new_period();
        }
        GlottalSample {
            voiced: self.tilt_state,
            aspiration,
        }
    }

    /// Al empezar cada periodo: jitter y shimmer nuevos.
    fn new_period(&mut self) {
        self.jitter = 1.0 + GLOTTAL_JITTER_RATIO * f64::from(self.noise.next_bipolar());
        self.shimmer = 10f32.powf(GLOTTAL_SHIMMER_DB * self.noise.next_bipolar() / 20.0);
        self.set_f0(self.f0_hz);
    }
}

#[cfg(test)]
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss
)]
mod tests {
    use super::*;

    fn rate(hz: u32) -> SampleRate {
        SampleRate::for_render(hz).unwrap()
    }

    /// Frecuencia medida por los cruces del inicio de periodo (subidas desde 0).
    fn measured_f0(hz: f64, sr: u32) -> f64 {
        let mut source = GlottalSource::new(rate(sr), 7);
        source.set_f0(hz);
        let seconds = 2.0;
        let frames = (f64::from(sr) * seconds) as usize;
        let mut starts = Vec::new();
        for i in 0..frames {
            let before = source.phase;
            source.next(0.6);
            if source.phase.0 < before.0 {
                starts.push(i);
            }
        }
        let span = (starts[starts.len() - 1] - starts[0]) as f64;
        (starts.len() - 1) as f64 * f64::from(sr) / span
    }

    #[test]
    fn period_matches_the_pitch_within_5_cents() {
        for sr in [44_100, 48_000] {
            for hz in [110.0, 440.0, 1000.0] {
                let got = measured_f0(hz, sr);
                let cents = 1200.0 * (got / hz).log2();
                assert!(cents.abs() < 5.0, "{hz} Hz a {sr}: {got} ({cents} cents)");
            }
        }
    }

    #[test]
    fn closed_phase_is_silent_before_the_tilt() {
        let mut source = GlottalSource::new(rate(48_000), 1);
        source.set_f0(100.0);
        // Con OQ 0,4, del 40 % al 100 % del periodo la derivada ingenua es 0.
        let mut max_closed: f32 = 0.0;
        for _ in 0..480 {
            let t = source.phase.to_unit();
            let s = source.next(0.4);
            if t > 0.6 {
                max_closed = max_closed.max(s.voiced.abs());
            }
        }
        // Solo queda la cola del paso bajo de la inclinación.
        assert!(max_closed < 0.2, "{max_closed}");
    }

    #[test]
    fn open_quotient_follows_the_tension() {
        assert!((open_quotient(0.0) - 0.8).abs() < 1e-6);
        assert!((open_quotient(1.0) - 0.4).abs() < 1e-6);
        assert!((open_quotient(f32::NAN) - 0.6).abs() < 1e-6);
    }

    #[test]
    fn same_seed_same_output() {
        let run = |seed| {
            let mut s = GlottalSource::new(rate(48_000), seed);
            s.set_f0(220.0);
            (0..4800).map(|_| s.next(0.6).voiced).collect::<Vec<_>>()
        };
        assert_eq!(run(3), run(3));
        assert_ne!(run(3), run(4));
    }

    #[test]
    fn f0_is_clamped() {
        let mut s = GlottalSource::new(rate(48_000), 1);
        s.set_f0(5.0);
        assert!((s.f0_hz() - VOICE_MIN_HZ).abs() < 1e-9);
        s.set_f0(10_000.0);
        assert!((s.f0_hz() - VOICE_MAX_HZ).abs() < 1e-9);
        s.set_f0(f64::NAN);
        assert!((s.f0_hz() - VOICE_MIN_HZ).abs() < 1e-9);
        for _ in 0..1000 {
            assert!(s.next(0.6).voiced.is_finite());
        }
    }
}
