//! Envolvente ADSR lineal (FR-005). RT-safe: sin reservas, sin locks, sin panics.
//!
//! - **Attack**: de nivel actual a 1 con pendiente `1 / attack` (tiempo de 0 a 1).
//! - **Decay**: de 1 al nivel de sustain en `decay` ms.
//! - **Sustain**: se mantiene en el nivel de sustain mientras la nota esté pulsada; si el
//!   nivel cambia en vivo, se desliza hacia él sin clics (`SUSTAIN_SLEW_MS`).
//! - **Release**: del nivel actual a 0 en `release` ms (la perilla indica la duración real
//!   de la cola, sea cual sea el nivel en que se suelta la nota).
//!
//! Por defecto (ataque 5 ms, sustain 100 %, release 30 ms) equivale a la envolvente
//! anti-clic original. Los mínimos de ataque y release son los tiempos anti-clic.

use crate::constants::{
    DECLICK_ATTACK_MS, DECLICK_RELEASE_MS, DEFAULT_DECAY_MS, MIN_DECAY_MS, SUSTAIN_SLEW_MS,
};
use crate::frame::SampleRate;

/// Etapa de la envolvente.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnvelopeStage {
    /// Silencio.
    Idle,
    /// Subiendo hacia 1.
    Attack,
    /// Bajando de 1 hacia el nivel de sustain.
    Decay,
    /// En el nivel de sustain.
    Sustain,
    /// Bajando hacia 0.
    Release,
}

/// Envolvente ADSR lineal.
#[derive(Debug, Clone)]
pub struct AdsrEnvelope {
    sample_rate: SampleRate,
    stage: EnvelopeStage,
    level: f32,
    attack_ms: f32,
    attack_step: f32,
    decay_ms: f32,
    decay_samples: f32,
    decay_step: f32,
    sustain: f32,
    sustain_slew_step: f32,
    release_ms: f32,
    release_samples: f32,
    release_step: f32,
}

impl AdsrEnvelope {
    /// Envolvente en reposo con los tiempos por defecto.
    pub fn new(sample_rate: SampleRate) -> Self {
        let mut envelope = Self {
            sample_rate,
            stage: EnvelopeStage::Idle,
            level: 0.0,
            attack_ms: DECLICK_ATTACK_MS,
            attack_step: 1.0 / samples_for(sample_rate, DECLICK_ATTACK_MS),
            decay_ms: DEFAULT_DECAY_MS,
            decay_samples: samples_for(sample_rate, DEFAULT_DECAY_MS),
            decay_step: 0.0,
            sustain: 1.0,
            sustain_slew_step: 1.0 / samples_for(sample_rate, SUSTAIN_SLEW_MS),
            release_ms: DECLICK_RELEASE_MS,
            release_samples: samples_for(sample_rate, DECLICK_RELEASE_MS),
            release_step: 0.0,
        };
        envelope.update_decay_step();
        envelope
    }

    /// Duración del ataque (de 0 a 1). Solo recalcula si cambia; un ataque en curso sigue
    /// desde su nivel actual con la nueva pendiente.
    pub fn set_attack_ms(&mut self, ms: f32) {
        let ms = at_least(ms, DECLICK_ATTACK_MS);
        if differs(ms, self.attack_ms) {
            self.attack_ms = ms;
            self.attack_step = 1.0 / samples_for(self.sample_rate, ms);
        }
    }

    /// Duración del decay (de 1 al nivel de sustain).
    pub fn set_decay_ms(&mut self, ms: f32) {
        let ms = at_least(ms, MIN_DECAY_MS);
        if differs(ms, self.decay_ms) {
            self.decay_ms = ms;
            self.decay_samples = samples_for(self.sample_rate, ms);
            self.update_decay_step();
        }
    }

    /// Nivel de sustain en `[0, 1]` (un valor no finito se trata como 1).
    pub fn set_sustain(&mut self, level: f32) {
        let level = if level.is_finite() {
            level.clamp(0.0, 1.0)
        } else {
            1.0
        };
        if differs(level, self.sustain) {
            self.sustain = level;
            self.update_decay_step();
        }
    }

    /// Duración del release (del nivel actual a 0). Si hay un release en curso, se reajusta
    /// para terminar en el nuevo tiempo contado desde ahora.
    pub fn set_release_ms(&mut self, ms: f32) {
        let ms = at_least(ms, DECLICK_RELEASE_MS);
        if differs(ms, self.release_ms) {
            self.release_ms = ms;
            self.release_samples = samples_for(self.sample_rate, ms);
            if self.stage == EnvelopeStage::Release {
                self.start_release();
            }
        }
    }

    fn update_decay_step(&mut self) {
        // Nunca 0: el decay siempre progresa aunque el sustain sea 1.
        self.decay_step = ((1.0 - self.sustain) / self.decay_samples).max(f32::EPSILON);
    }

    fn start_release(&mut self) {
        self.release_step = self.level / self.release_samples;
        if self.release_step <= 0.0 {
            self.level = 0.0;
            self.stage = EnvelopeStage::Idle;
        } else {
            self.stage = EnvelopeStage::Release;
        }
    }

    /// Abre la puerta. Desde reposo o release ataca desde el nivel actual (sin clic).
    /// En Decay / Sustain (legato) vuelve a atacar solo si el nivel está por debajo de 1,
    /// para que los sonidos percusivos (sustain bajo) suenen en cada nota nueva.
    pub fn gate_on(&mut self) {
        match self.stage {
            EnvelopeStage::Idle | EnvelopeStage::Release => self.stage = EnvelopeStage::Attack,
            EnvelopeStage::Decay | EnvelopeStage::Sustain if self.level < 1.0 => {
                self.stage = EnvelopeStage::Attack;
            }
            EnvelopeStage::Attack | EnvelopeStage::Decay | EnvelopeStage::Sustain => {}
        }
    }

    /// Cierra la puerta.
    pub fn gate_off(&mut self) {
        if !matches!(self.stage, EnvelopeStage::Idle | EnvelopeStage::Release) {
            self.start_release();
        }
    }

    /// Avanza una muestra y devuelve el nivel en `[0, 1]`.
    pub fn next_sample(&mut self) -> f32 {
        match self.stage {
            EnvelopeStage::Attack => {
                self.level += self.attack_step;
                // Tolerancia de medio paso: absorbe el error acumulado de f32.
                if self.level >= 1.0 - 0.5 * self.attack_step {
                    self.level = 1.0;
                    self.stage = EnvelopeStage::Decay;
                }
            }
            EnvelopeStage::Decay => {
                if self.level > self.sustain {
                    self.level -= self.decay_step;
                    if self.level <= self.sustain + 0.5 * self.decay_step {
                        self.level = self.sustain;
                        self.stage = EnvelopeStage::Sustain;
                    }
                } else {
                    // Sustain subido durante el decay: Sustain se desliza hasta él.
                    self.stage = EnvelopeStage::Sustain;
                }
            }
            EnvelopeStage::Sustain => {
                let diff = self.sustain - self.level;
                if diff.abs() <= self.sustain_slew_step {
                    self.level = self.sustain;
                } else {
                    self.level += self.sustain_slew_step.copysign(diff);
                }
            }
            EnvelopeStage::Release => {
                self.level -= self.release_step;
                if self.level <= 0.5 * self.release_step {
                    self.level = 0.0;
                    self.stage = EnvelopeStage::Idle;
                }
            }
            EnvelopeStage::Idle => {}
        }
        self.level
    }

    /// Etapa actual.
    pub const fn stage(&self) -> EnvelopeStage {
        self.stage
    }

    /// Nivel actual.
    pub const fn level(&self) -> f32 {
        self.level
    }

    /// `true` si está en silencio.
    pub fn is_idle(&self) -> bool {
        self.stage == EnvelopeStage::Idle
    }
}

/// Satura `ms` a `min` como mínimo; un valor no finito toma `min`.
fn at_least(ms: f32, min: f32) -> f32 {
    if ms.is_finite() { ms.max(min) } else { min }
}

fn differs(a: f32, b: f32) -> bool {
    (a - b).abs() > f32::EPSILON
}

/// Muestras (≥ 1) de una duración en ms, como `f32`.
fn samples_for(sample_rate: SampleRate, ms: f32) -> f32 {
    // samples_for_ms ≥ 1 y acotado (≤ 5 s · 384 kHz ≪ 2^24): exacto en f32.
    #[allow(clippy::cast_precision_loss)]
    let samples = sample_rate.samples_for_ms(ms) as f32;
    samples
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env() -> AdsrEnvelope {
        AdsrEnvelope::new(SampleRate::for_render(48_000).unwrap())
    }

    fn run(e: &mut AdsrEnvelope, n: usize) -> f32 {
        let mut v = 0.0;
        for _ in 0..n {
            v = e.next_sample();
        }
        v
    }

    #[test]
    fn attack_reaches_one_in_5ms_then_sustains_at_full_level_by_default() {
        let mut e = env();
        e.gate_on();
        assert!(run(&mut e, 239) < 1.0);
        assert_eq!(run(&mut e, 1), 1.0);
        assert_eq!(e.stage(), EnvelopeStage::Decay);
        assert_eq!(run(&mut e, 1), 1.0);
        assert_eq!(e.stage(), EnvelopeStage::Sustain);
        assert_eq!(run(&mut e, 10_000), 1.0);
    }

    #[test]
    fn release_reaches_zero_in_30ms() {
        let mut e = env();
        e.gate_on();
        run(&mut e, 240);
        e.gate_off();
        assert!(run(&mut e, 1439) > 0.0);
        assert_eq!(run(&mut e, 1), 0.0);
        assert!(e.is_idle());
    }

    #[test]
    fn decay_reaches_sustain_level_in_decay_time() {
        let mut e = env();
        e.set_decay_ms(100.0);
        e.set_sustain(0.25);
        e.gate_on();
        run(&mut e, 240);
        // 100 ms a 48 kHz = 4800 muestras de 1 a 0,25.
        let mid = run(&mut e, 2_400);
        assert!((mid - 0.625).abs() < 0.01, "{mid}");
        assert!(run(&mut e, 2_390) > 0.25);
        assert_eq!(run(&mut e, 20), 0.25);
        assert_eq!(e.stage(), EnvelopeStage::Sustain);
        assert_eq!(run(&mut e, 10_000), 0.25);
    }

    #[test]
    fn release_duration_does_not_depend_on_level() {
        let mut e = env();
        e.set_sustain(0.5);
        e.set_decay_ms(5.0);
        e.set_release_ms(100.0);
        e.gate_on();
        run(&mut e, 2_000);
        e.gate_off();
        // 100 ms = 4800 muestras aunque se parta de 0,5.
        assert!(run(&mut e, 4_790) > 0.0);
        assert_eq!(run(&mut e, 20), 0.0);
        assert!(e.is_idle());
    }

    #[test]
    fn zero_sustain_is_percussive_and_releases_instantly() {
        let mut e = env();
        e.set_sustain(0.0);
        e.set_decay_ms(50.0);
        e.gate_on();
        assert_eq!(run(&mut e, 240 + 2_400 + 10), 0.0);
        assert_eq!(e.stage(), EnvelopeStage::Sustain);
        e.gate_off();
        assert!(e.is_idle());
    }

    #[test]
    fn sustain_change_while_held_glides_without_jumps() {
        let mut e = env();
        e.gate_on();
        run(&mut e, 300);
        e.set_sustain(0.2);
        let mut previous = e.level();
        for _ in 0..3_000 {
            let level = e.next_sample();
            assert!((level - previous).abs() < 0.01);
            previous = level;
        }
        assert!((previous - 0.2).abs() < 1e-6);
        e.set_sustain(0.9);
        assert!((run(&mut e, 3_000) - 0.9).abs() < 1e-6);
    }

    #[test]
    fn legato_retriggers_only_below_full_level() {
        let mut e = env();
        e.gate_on();
        run(&mut e, 241);
        e.gate_on();
        assert_eq!(e.stage(), EnvelopeStage::Sustain);
        e.set_sustain(0.3);
        run(&mut e, 10_000);
        e.gate_on();
        assert_eq!(e.stage(), EnvelopeStage::Attack);
        let next = e.next_sample();
        assert!(
            next > 0.3 && next < 0.31,
            "ataca desde el nivel actual: {next}"
        );
    }

    #[test]
    fn attack_time_is_adjustable() {
        let mut e = env();
        e.set_attack_ms(250.0);
        e.gate_on();
        let half = run(&mut e, 6_000);
        assert!((half - 0.5).abs() < 0.01, "{half}");
        assert!(run(&mut e, 5_990) < 1.0);
        assert_eq!(run(&mut e, 20), 1.0);
    }

    #[test]
    fn release_time_is_adjustable() {
        let mut e = env();
        e.set_release_ms(500.0);
        e.gate_on();
        run(&mut e, 240);
        e.gate_off();
        // El error acumulado de f32 en rampas largas desplaza el final unas pocas muestras.
        assert!(run(&mut e, 23_990) > 0.0);
        assert_eq!(run(&mut e, 20), 0.0);
        assert!(e.is_idle());
    }

    #[test]
    fn invalid_or_too_short_times_are_clamped() {
        let mut e = env();
        e.set_attack_ms(0.0);
        e.set_attack_ms(f32::INFINITY);
        e.set_release_ms(1.0);
        e.set_release_ms(f32::NAN);
        e.set_decay_ms(f32::NAN);
        e.set_sustain(f32::NAN);
        e.gate_on();
        assert!(run(&mut e, 239) < 1.0);
        assert_eq!(run(&mut e, 2), 1.0);
        e.gate_off();
        assert!(run(&mut e, 1439) > 0.0);
        assert_eq!(run(&mut e, 1), 0.0);
    }

    #[test]
    fn retrigger_from_release_continues_from_level() {
        let mut e = env();
        e.gate_on();
        run(&mut e, 240);
        e.gate_off();
        let level = run(&mut e, 720);
        e.gate_on();
        let next = e.next_sample();
        assert!(next > level && next - level < 0.01);
    }

    #[test]
    fn gate_off_while_idle_stays_idle() {
        let mut e = env();
        e.gate_off();
        assert!(e.is_idle());
        assert_eq!(e.next_sample(), 0.0);
    }
}
