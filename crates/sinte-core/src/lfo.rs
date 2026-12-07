//! LFO global (spec 004): oscilador de baja frecuencia con fase Q0.32 que modula pitch
//! (vibrato), volumen (trémolo) y corte del filtro.
//!
//! RT-safe (Principio I): sin reservas, sin locks y sin caminos de panic.

use crate::frame::SampleRate;
use crate::noise::Noise;
use crate::params::LfoWave;
use crate::phase::{Phase, increment_for};
use std::f32::consts::TAU;

/// Valor uniforme en `[-1, 1)` a partir del generador de ruido.
fn random_bipolar(noise: &mut Noise) -> f32 {
    // 24 bits aleatorios → [0, 1) exacto en f32.
    #[allow(clippy::cast_precision_loss)]
    let unit = (noise.next_u32() >> 8) as f32 / 16_777_216.0;
    2.0 * unit - 1.0
}

/// Valor de la forma `wave` (salvo S&H) en la posición `t ∈ [0, 1)` del ciclo.
/// Todas empiezan en su punto de reposo o su máximo y están en `[-1, 1]`.
pub fn wave_value(wave: LfoWave, t: f32, held: f32) -> f32 {
    match wave {
        LfoWave::Sine => (TAU * t).sin(),
        LfoWave::Triangle => {
            if t < 0.25 {
                4.0 * t
            } else if t < 0.75 {
                2.0 - 4.0 * t
            } else {
                4.0 * t - 4.0
            }
        }
        LfoWave::Square => {
            if t < 0.5 {
                1.0
            } else {
                -1.0
            }
        }
        LfoWave::Saw => 1.0 - 2.0 * t,
        LfoWave::SampleHold => held,
    }
}

/// LFO.
#[derive(Debug, Clone)]
pub struct Lfo {
    sample_rate: SampleRate,
    phase: Phase,
    increment: u32,
    rate_hz: f32,
    wave: LfoWave,
    held: f32,
}

impl Lfo {
    /// LFO en fase 0 a `rate_hz`.
    pub fn new(sample_rate: SampleRate, rate_hz: f32, wave: LfoWave) -> Self {
        let mut lfo = Self {
            sample_rate,
            phase: Phase(0),
            increment: 0,
            // Distinto de cualquier velocidad válida: fuerza el cálculo del incremento.
            rate_hz: -1.0,
            wave,
            held: 0.0,
        };
        lfo.set_rate_hz(rate_hz);
        lfo
    }

    /// Cambia la velocidad (la fase continúa: sin saltos). Valores no finitos se ignoran.
    pub fn set_rate_hz(&mut self, rate_hz: f32) {
        if !rate_hz.is_finite() {
            return;
        }
        let hz = rate_hz.max(0.0);
        if (hz - self.rate_hz).abs() > f32::EPSILON {
            self.rate_hz = hz;
            self.increment = increment_for(f64::from(hz), self.sample_rate.as_f64());
        }
    }

    /// Cambia la forma.
    pub fn set_wave(&mut self, wave: LfoWave) {
        self.wave = wave;
    }

    /// Vuelve al inicio del ciclo (nota que empieza desde silencio). En S&H elige un valor
    /// nuevo; las demás formas no consumen ruido.
    pub fn reset(&mut self, noise: &mut Noise) {
        self.phase = Phase(0);
        if self.wave == LfoWave::SampleHold {
            self.held = random_bipolar(noise);
        }
    }

    /// Valor en la posición actual, sin avanzar.
    pub fn value(&self) -> f32 {
        wave_value(self.wave, self.phase.to_unit(), self.held)
    }

    /// Avanza una muestra y devuelve el valor en `[-1, 1]`.
    pub fn next(&mut self, noise: &mut Noise) -> f32 {
        let value = self.value();
        self.advance(noise);
        value
    }

    /// Avanza una muestra sin calcular el valor (LFO sin destino: ahorra la trigonometría,
    /// pero la fase sigue corriendo y S&H sigue renovándose).
    pub fn advance(&mut self, noise: &mut Noise) {
        let next = self.phase.advanced(self.increment);
        if next.0 < self.phase.0 && self.wave == LfoWave::SampleHold {
            self.held = random_bipolar(noise);
        }
        self.phase = next;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sr() -> SampleRate {
        SampleRate::for_render(48_000).unwrap()
    }

    fn run(lfo: &mut Lfo, n: usize) -> Vec<f32> {
        let mut noise = Noise::new(3);
        (0..n).map(|_| lfo.next(&mut noise)).collect()
    }

    #[test]
    fn all_waves_stay_in_range_and_start_sensibly() {
        for wave in LfoWave::ALL {
            for i in 0..1_000_u16 {
                let v = wave_value(wave, f32::from(i) / 1_000.0, 0.3);
                assert!((-1.0..=1.0).contains(&v), "{wave:?} {v}");
            }
        }
        assert_eq!(wave_value(LfoWave::Sine, 0.0, 0.0), 0.0);
        assert_eq!(wave_value(LfoWave::Triangle, 0.0, 0.0), 0.0);
        assert_eq!(wave_value(LfoWave::Triangle, 0.25, 0.0), 1.0);
        assert_eq!(wave_value(LfoWave::Square, 0.6, 0.0), -1.0);
        assert_eq!(wave_value(LfoWave::Saw, 0.0, 0.0), 1.0);
        assert_eq!(wave_value(LfoWave::SampleHold, 0.7, 0.3), 0.3);
    }

    #[test]
    fn rate_sets_the_period() {
        // 4 Hz a 48 kHz: el seno cruza 0 hacia arriba cada 12 000 muestras.
        let mut lfo = Lfo::new(sr(), 4.0, LfoWave::Sine);
        let v = run(&mut lfo, 48_000);
        let rising = v.windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0).count();
        assert_eq!(rising, 3, "4 ciclos en 1 s, el primero empieza en 0");
        assert!((v[3_000] - 1.0).abs() < 1e-3, "pico a un cuarto de ciclo");
    }

    #[test]
    fn slow_rates_work_below_one_hertz() {
        let mut lfo = Lfo::new(sr(), 0.05, LfoWave::Saw);
        let v = run(&mut lfo, 480_000);
        // 10 s a 0,05 Hz = medio ciclo de sierra: de 1 a ≈ 0.
        assert!((v[0] - 1.0).abs() < 1e-6);
        assert!(v[479_999].abs() < 0.01, "{}", v[479_999]);
    }

    #[test]
    fn sample_and_hold_changes_once_per_cycle() {
        let mut lfo = Lfo::new(sr(), 10.0, LfoWave::SampleHold);
        let v = run(&mut lfo, 48_000);
        let changes = v.windows(2).filter(|w| (w[0] - w[1]).abs() > 1e-9).count();
        assert!((9..=10).contains(&changes), "{changes}");
        assert!(v.iter().all(|x| (-1.0..1.0).contains(x)));
    }

    #[test]
    fn reset_restarts_the_cycle_and_only_s_and_h_uses_noise() {
        let mut noise = Noise::new(9);
        let mut reference = noise.clone();
        let mut lfo = Lfo::new(sr(), 5.0, LfoWave::Sine);
        run(&mut lfo, 1_234);
        lfo.reset(&mut noise);
        assert_eq!(lfo.next(&mut noise), 0.0);
        assert_eq!(
            noise.next_u32(),
            reference.next_u32(),
            "el seno no consume ruido"
        );
    }

    #[test]
    fn rate_change_keeps_the_phase() {
        let mut lfo = Lfo::new(sr(), 1.0, LfoWave::Saw);
        let before = run(&mut lfo, 12_000);
        lfo.set_rate_hz(2.0);
        let after = run(&mut lfo, 1);
        assert!((after[0] - before[11_999]).abs() < 1e-3, "sin salto");
        lfo.set_rate_hz(f32::NAN);
        assert!((lfo.rate_hz - 2.0).abs() < 1e-6);
    }
}
