//! Formas de onda (trait [`Shape`]). Para añadir una nueva forma se implementa `Shape` y se
//! registra en [`Waveform::shape`], el único `match` de despacho (Principio V, OCP).

use crate::constants::{PULSE_DUTY_CYCLE, SAW_PULSE_MIX_GAIN};
use crate::noise::Noise;
use crate::params::Waveform;
use crate::polyblep::{poly_blep, wrap_unit};
use std::f32::consts::TAU;

/// Forma de onda evaluable.
///
/// Contrato: para `t ∈ [0, 1)` y `dt ∈ [0, 0.5]` devuelve un valor finito en `[-1.1, 1.1]`.
pub trait Shape: Sync {
    /// Valor de la forma de onda en la fase `t` con incremento `dt`.
    fn value(&self, t: f32, dt: f32, noise: &mut Noise) -> f32;
}

/// Cota de la salida de [`Pulse`] (contrato de [`Shape`]).
const PULSE_LIMIT: f32 = 1.1;

/// Senoidal.
#[derive(Debug, Clone, Copy)]
pub struct Sine;
/// Triangular (en fase con la senoidal).
#[derive(Debug, Clone, Copy)]
pub struct Triangle;
/// Cuadrada band-limited (`PolyBLEP`).
#[derive(Debug, Clone, Copy)]
pub struct Square;
/// Pulso band-limited con ciclo de trabajo fijo.
#[derive(Debug, Clone, Copy)]
pub struct Pulse {
    /// Fracción del periodo en alto, `(0, 1)`.
    pub duty: f32,
}
/// Diente de sierra ascendente band-limited.
#[derive(Debug, Clone, Copy)]
pub struct Saw;
/// Sierra y pulso sumados (spec 012, como los interruptores del Juno).
#[derive(Debug, Clone, Copy)]
pub struct SawPulse {
    /// Ciclo de trabajo de la parte de pulso, `(0, 1)`.
    pub duty: f32,
}
/// Ruido blanco (ignora la fase).
#[derive(Debug, Clone, Copy)]
pub struct WhiteNoise;
/// Cuerda pulsada (spec 021). La cuerda tiene estado y la genera la voz
/// ([`crate::string::StereoString`]); como forma de onda es silencio.
#[derive(Debug, Clone, Copy)]
pub struct Pluck;

impl Shape for Sine {
    fn value(&self, t: f32, _dt: f32, _noise: &mut Noise) -> f32 {
        (t * TAU).sin()
    }
}

impl Shape for Triangle {
    fn value(&self, t: f32, _dt: f32, _noise: &mut Noise) -> f32 {
        1.0 - 4.0 * (wrap_unit(t + 0.25) - 0.5).abs()
    }
}

impl Shape for Square {
    fn value(&self, t: f32, dt: f32, noise: &mut Noise) -> f32 {
        Pulse { duty: 0.5 }.value(t, dt, noise)
    }
}

impl Shape for Pulse {
    fn value(&self, t: f32, dt: f32, _noise: &mut Noise) -> f32 {
        let naive = if t < self.duty { 1.0 } else { -1.0 };
        // Con ciclos estrechos (PWM) y `dt` grande los dos residuos se solapan: se acota.
        (naive + poly_blep(t, dt) - poly_blep(wrap_unit(t + 1.0 - self.duty), dt))
            .clamp(-PULSE_LIMIT, PULSE_LIMIT)
    }
}

impl Shape for Saw {
    fn value(&self, t: f32, dt: f32, _noise: &mut Noise) -> f32 {
        (2.0 * t - 1.0) - poly_blep(t, dt)
    }
}

impl Shape for SawPulse {
    fn value(&self, t: f32, dt: f32, noise: &mut Noise) -> f32 {
        SAW_PULSE_MIX_GAIN
            * (Saw.value(t, dt, noise) + Pulse { duty: self.duty }.value(t, dt, noise))
    }
}

impl Shape for WhiteNoise {
    fn value(&self, _t: f32, _dt: f32, noise: &mut Noise) -> f32 {
        noise.next_bipolar()
    }
}

impl Shape for Pluck {
    fn value(&self, _t: f32, _dt: f32, _noise: &mut Noise) -> f32 {
        0.0
    }
}

static SINE: Sine = Sine;
static TRIANGLE: Triangle = Triangle;
static SQUARE: Square = Square;
static PULSE: Pulse = Pulse {
    duty: PULSE_DUTY_CYCLE,
};
static SAW: Saw = Saw;
static WHITE_NOISE: WhiteNoise = WhiteNoise;
static PLUCK: Pluck = Pluck;
static SAW_PULSE: SawPulse = SawPulse {
    duty: PULSE_DUTY_CYCLE,
};

impl Waveform {
    /// Implementación de la forma de onda (sin reservas: referencias estáticas).
    pub fn shape(self) -> &'static dyn Shape {
        match self {
            Self::Sine => &SINE,
            Self::Triangle => &TRIANGLE,
            Self::Square => &SQUARE,
            Self::Pulse => &PULSE,
            Self::Saw => &SAW,
            Self::Noise => &WHITE_NOISE,
            Self::SawPulse => &SAW_PULSE,
            Self::Pluck => &PLUCK,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn eval(w: Waveform, t: f32) -> f32 {
        w.shape().value(t, 0.0, &mut Noise::new(1))
    }

    #[test]
    fn sine_key_points() {
        assert!(eval(Waveform::Sine, 0.0).abs() < 1e-6);
        assert!((eval(Waveform::Sine, 0.25) - 1.0).abs() < 1e-6);
        assert!((eval(Waveform::Sine, 0.75) + 1.0).abs() < 1e-6);
    }

    #[test]
    fn triangle_is_in_phase_with_sine() {
        assert!(eval(Waveform::Triangle, 0.0).abs() < 1e-6);
        assert!((eval(Waveform::Triangle, 0.25) - 1.0).abs() < 1e-6);
        assert!((eval(Waveform::Triangle, 0.75) + 1.0).abs() < 1e-6);
    }

    #[test]
    fn square_and_pulse_levels() {
        assert_eq!(eval(Waveform::Square, 0.25), 1.0);
        assert_eq!(eval(Waveform::Square, 0.75), -1.0);
        assert_eq!(eval(Waveform::Pulse, 0.1), 1.0);
        assert_eq!(eval(Waveform::Pulse, 0.3), -1.0);
    }

    #[test]
    fn saw_ramps_up() {
        assert!((eval(Waveform::Saw, 0.5)).abs() < 1e-6);
        assert!(eval(Waveform::Saw, 0.9) > eval(Waveform::Saw, 0.1));
    }

    #[test]
    fn polyblep_softens_saw_jump() {
        let dt = 0.02;
        let mut n = Noise::new(1);
        let before = Saw.value(1.0 - dt / 2.0, dt, &mut n);
        let after = Saw.value(dt / 2.0, dt, &mut n);
        let naive_jump = (2.0 * (1.0 - dt / 2.0) - 1.0) - (2.0 * (dt / 2.0) - 1.0);
        // PolyBLEP reparte el salto entre las dos muestras vecinas a la discontinuidad.
        assert!(
            (before - after).abs() < 0.8 * naive_jump,
            "salto {}",
            before - after
        );
    }

    #[test]
    fn pulse_duty_sets_the_high_fraction() {
        let mut n = Noise::new(1);
        for duty in [0.05, 0.25, 0.5, 0.95] {
            let high = (0..1000_u16)
                .filter(|&i| Pulse { duty }.value(f32::from(i) / 1000.0, 0.0, &mut n) > 0.0)
                .fold(0.0_f32, |count, _| count + 1.0);
            assert!((high - duty * 1000.0).abs() <= 1.0, "{duty}: {high}");
        }
    }

    #[test]
    fn saw_pulse_is_half_the_sum() {
        let mut n = Noise::new(1);
        for i in 0..100_u8 {
            let t = f32::from(i) / 100.0;
            let sum = Saw.value(t, 0.0, &mut n) + Pulse { duty: 0.4 }.value(t, 0.0, &mut n);
            let mix = SawPulse { duty: 0.4 }.value(t, 0.0, &mut n);
            assert!((mix - sum / 2.0).abs() < 1e-6, "{t}");
        }
        // Al cerrar el ciclo los saltos de sierra (−2) y pulso (+2) se anulan.
        assert!(eval(Waveform::SawPulse, 0.999).abs() < 0.01);
        assert!(eval(Waveform::SawPulse, 0.0).abs() < 1e-6);
    }

    #[test]
    fn narrow_pulses_respect_contract() {
        let mut noise = Noise::new(3);
        for duty in [0.05, 0.1, 0.5, 0.9, 0.95] {
            for dt in [0.0, 0.05, 0.25, 0.45, 0.5] {
                for i in 0..1000_u16 {
                    let t = f32::from(i) / 1000.0;
                    let v = Pulse { duty }.value(t, dt, &mut noise);
                    assert!(v.is_finite() && v.abs() <= 1.1, "{duty} {dt} {v}");
                    let v = SawPulse { duty }.value(t, dt, &mut noise);
                    assert!(v.is_finite() && v.abs() <= 1.1, "mezcla {duty} {dt} {v}");
                }
            }
        }
    }

    #[test]
    fn pluck_shape_is_silent_the_voice_plays_the_string() {
        for i in 0..100_u8 {
            assert_eq!(eval(Waveform::Pluck, f32::from(i) / 100.0), 0.0);
        }
    }

    #[test]
    fn all_shapes_respect_contract() {
        let mut noise = Noise::new(3);
        for w in Waveform::ALL {
            for dt in [0.0, 0.001, 0.05, 0.25, 0.5] {
                for i in 0..1000_u16 {
                    let t = f32::from(i) / 1000.0;
                    let v = w.shape().value(t, dt, &mut noise);
                    assert!(v.is_finite() && v.abs() <= 1.1, "{w:?} t={t} dt={dt} v={v}");
                }
            }
        }
    }
}
