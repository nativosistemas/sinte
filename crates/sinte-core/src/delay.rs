//! Delay estéreo (spec 006): línea circular con lectura interpolada, tiempo suavizado
//! (desliz tipo cinta) y paso bajo en la realimentación (cada repetición más oscura).
//!
//! El búfer se reserva en [`StereoDelay::new`]; el procesado es RT-safe (Principio I).

use crate::constants::{
    DELAY_DAMP_HZ, DELAY_TIME_SMOOTHING_MS, EFFECT_SILENCE_THRESHOLD, FILTER_DENORMAL_FLOOR,
    MAX_DELAY_FEEDBACK, MAX_DELAY_MS, MIN_DELAY_MS, PARAM_SMOOTHING_MS,
};
use crate::frame::SampleRate;
use crate::smoother::Smoother;
use std::f32::consts::TAU;

/// Margen de muestras de la línea por encima del retardo máximo (interpolación).
const LINE_MARGIN_SAMPLES: usize = 2;

/// Anula valores diminutos o no finitos (denormales, estado envenenado).
pub(crate) fn flush(x: f32) -> f32 {
    if x.is_finite() && x.abs() >= FILTER_DENORMAL_FLOOR {
        x
    } else {
        0.0
    }
}

/// Muestras (≥ 1) de una duración en ms.
pub(crate) fn samples_for(sample_rate: SampleRate, ms: f32) -> usize {
    usize::try_from(sample_rate.samples_for_ms(ms)).unwrap_or(usize::MAX)
}

/// Parte entera y fraccionaria de un retardo en muestras (`d ≥ 0`, ya acotado).
fn split_delay(samples: f32) -> (usize, f32) {
    let whole = samples.floor();
    // `samples` está acotado a la longitud de la línea: cabe en usize sin pérdida.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let index = whole as usize;
    (index, samples - whole)
}

/// Un canal de la línea de retardo.
#[derive(Debug, Clone)]
struct Line {
    buffer: Vec<f32>,
    lowpass: f32,
}

impl Line {
    fn new(len: usize) -> Self {
        Self {
            buffer: vec![0.0; len],
            lowpass: 0.0,
        }
    }

    fn at(&self, index: usize) -> f32 {
        self.buffer.get(index).copied().unwrap_or(0.0)
    }

    /// Lee la muestra escrita hace `delay` muestras (interpolación lineal).
    fn read(&self, write: usize, delay: f32) -> f32 {
        let len = self.buffer.len();
        let (whole, frac) = split_delay(delay);
        let a = self.at((write + len - whole) % len);
        let b = self.at((write + len - whole - 1) % len);
        a + (b - a) * frac
    }

    fn write(&mut self, write: usize, input: f32, echo: f32, feedback: f32, damp: f32) {
        self.lowpass = flush(self.lowpass + damp * (echo - self.lowpass));
        if let Some(slot) = self.buffer.get_mut(write) {
            *slot = flush(input + self.lowpass * feedback);
        }
    }
}

/// Delay estéreo. [`StereoDelay::process`] devuelve solo la señal húmeda (los ecos).
#[derive(Debug, Clone)]
pub struct StereoDelay {
    sample_rate: SampleRate,
    left: Line,
    right: Line,
    write: usize,
    time_samples: Smoother,
    feedback: Smoother,
    damp: f32,
    quiet_samples: usize,
}

impl StereoDelay {
    /// Delay en silencio con la línea dimensionada para `MAX_DELAY_MS` (reserva memoria:
    /// llamar antes de arrancar el audio).
    pub fn new(sample_rate: SampleRate, time_ms: f32, feedback: f32) -> Self {
        let len = samples_for(sample_rate, MAX_DELAY_MS) + LINE_MARGIN_SAMPLES;
        let damp_ratio = f64::from(TAU * DELAY_DAMP_HZ) / sample_rate.as_f64();
        // Coeficiente en (0, 1): exacto de sobra en f32.
        #[allow(clippy::cast_possible_truncation)]
        let damp = (1.0 - (-damp_ratio).exp()) as f32;
        Self {
            sample_rate,
            left: Line::new(len),
            right: Line::new(len),
            write: 0,
            time_samples: Smoother::new(
                Self::to_samples(sample_rate, time_ms, len),
                DELAY_TIME_SMOOTHING_MS,
                sample_rate,
            ),
            feedback: Smoother::new(clamp_feedback(feedback), PARAM_SMOOTHING_MS, sample_rate),
            damp,
            quiet_samples: len,
        }
    }

    fn len(&self) -> usize {
        self.left.buffer.len()
    }

    /// Retardo en muestras, acotado a la línea.
    fn to_samples(sample_rate: SampleRate, ms: f32, len: usize) -> f32 {
        let ms = if ms.is_finite() {
            ms.clamp(MIN_DELAY_MS, MAX_DELAY_MS)
        } else {
            MIN_DELAY_MS
        };
        let max =
            samples_for(sample_rate, MAX_DELAY_MS).min(len.saturating_sub(LINE_MARGIN_SAMPLES));
        // Tamaños acotados (≤ 2 s · 384 kHz < 2^24): exactos en f32.
        #[allow(clippy::cast_precision_loss)]
        let samples = (sample_rate.samples_for_ms(ms) as f32).clamp(1.0, max as f32);
        samples
    }

    /// Nuevo tiempo (se desliza en `DELAY_TIME_SMOOTHING_MS`).
    pub fn set_time_ms(&mut self, ms: f32) {
        let samples = Self::to_samples(self.sample_rate, ms, self.len());
        self.time_samples.set_target(samples);
    }

    /// Nueva realimentación (`0..=MAX_DELAY_FEEDBACK`).
    pub fn set_feedback(&mut self, feedback: f32) {
        self.feedback.set_target(clamp_feedback(feedback));
    }

    /// Asienta tiempo y realimentación (render offline).
    pub fn settle(&mut self) {
        self.time_samples.settle();
        self.feedback.settle();
    }

    /// `true` si la cola es inaudible (−120 dB) desde hace al menos una línea completa.
    pub fn is_silent(&self) -> bool {
        self.quiet_samples >= self.len()
    }

    /// Procesa un frame y devuelve los ecos (sin la señal seca).
    pub fn process(&mut self, l: f32, r: f32) -> (f32, f32) {
        let delay = self.time_samples.next_sample();
        let feedback = self.feedback.next_sample();
        let echo_l = self.left.read(self.write, delay);
        let echo_r = self.right.read(self.write, delay);
        self.left.write(self.write, l, echo_l, feedback, self.damp);
        self.right.write(self.write, r, echo_r, feedback, self.damp);
        self.write = (self.write + 1) % self.len();
        let loud = echo_l.abs().max(echo_r.abs()).max(l.abs()).max(r.abs());
        self.quiet_samples = if loud < EFFECT_SILENCE_THRESHOLD {
            self.quiet_samples.saturating_add(1)
        } else {
            0
        };
        (echo_l, echo_r)
    }
}

fn clamp_feedback(feedback: f32) -> f32 {
    if feedback.is_finite() {
        feedback.clamp(0.0, MAX_DELAY_FEEDBACK)
    } else {
        0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sr() -> SampleRate {
        SampleRate::for_render(48_000).unwrap()
    }

    /// Respuesta (canal L) a un impulso unitario.
    fn impulse_response(delay: &mut StereoDelay, n: usize) -> Vec<f32> {
        (0..n)
            .map(|i| {
                let x = if i == 0 { 1.0 } else { 0.0 };
                delay.process(x, 0.0).0
            })
            .collect()
    }

    #[test]
    fn first_echo_is_exact_and_later_ones_decay() {
        let mut d = StereoDelay::new(sr(), 250.0, 0.5);
        let y = impulse_response(&mut d, 40_000);
        // 250 ms = 12 000 muestras: el primer eco es el impulso intacto.
        assert!((y[12_000] - 1.0).abs() < 1e-6);
        assert!(
            y[..12_000].iter().all(|v| v.abs() < 1e-9),
            "nada antes del eco"
        );
        // Segundo eco: misma energía DC (paso bajo de ganancia 1) escalada por la realimentación.
        let second: f32 = y[23_990..24_200].iter().sum();
        assert!((second - 0.5).abs() < 0.01, "{second}");
        let second_peak = y[23_990..24_200].iter().copied().fold(0.0, f32::max);
        assert!(second_peak < 0.5, "más oscuro: el paso bajo lo ensancha");
    }

    #[test]
    fn max_feedback_is_stable_and_eventually_silent() {
        let mut d = StereoDelay::new(sr(), 10.0, 5.0);
        let y = impulse_response(&mut d, 480_000);
        assert!(y.iter().all(|v| v.is_finite() && v.abs() <= 1.0));
        assert!(y[470_000..].iter().all(|v| v.abs() < 1e-3));
    }

    #[test]
    fn silence_detection() {
        let mut d = StereoDelay::new(sr(), 100.0, 0.0);
        assert!(d.is_silent(), "empieza en silencio");
        d.process(1.0, 1.0);
        assert!(!d.is_silent());
        for _ in 0..(d.len() + 10_000) {
            d.process(0.0, 0.0);
        }
        assert!(d.is_silent());
    }

    #[test]
    fn time_changes_glide_without_jumps() {
        let mut d = StereoDelay::new(sr(), 100.0, 0.0);
        let sine = |i: usize| {
            #[allow(clippy::cast_precision_loss)]
            let t = i as f32 / 48_000.0;
            (TAU * 220.0 * t).sin()
        };
        let mut previous = 0.0;
        let mut max_step = 0.0_f32;
        for i in 0..48_000 {
            if i == 20_000 {
                d.set_time_ms(300.0);
            }
            let (y, _) = d.process(sine(i), 0.0);
            if i > 5_000 {
                max_step = max_step.max((y - previous).abs());
            }
            previous = y;
        }
        // 220 Hz cambia ≈ 0,029 por muestra; un salto de lectura daría ≈ 1.
        assert!(max_step < 0.1, "{max_step}");
    }

    #[test]
    fn non_finite_input_does_not_poison_the_line() {
        let mut d = StereoDelay::new(sr(), 10.0, 0.5);
        d.process(f32::NAN, f32::INFINITY);
        for _ in 0..2_000 {
            let (l, r) = d.process(0.1, 0.1);
            assert!(l.is_finite() && r.is_finite());
        }
    }
}
