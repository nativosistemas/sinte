//! Chorus estéreo estilo Juno (spec 012): una línea corta por canal cuyo retardo modula un
//! triángulo en contrafase (L +, R −), como el chorus BBD de los Juno, con paso bajo en el
//! húmedo. Modos I, II e I+II; los cambios de modo se funden (sin clics).
//!
//! El búfer se reserva en [`Chorus::new`]; el procesado es RT-safe (Principio I).

use crate::constants::{
    CHORUS_BOTH_CENTER_MS, CHORUS_BOTH_DEPTH_MS, CHORUS_BOTH_RATE_HZ, CHORUS_CENTER_MS,
    CHORUS_FADE_MS, CHORUS_I_DEPTH_MS, CHORUS_I_RATE_HZ, CHORUS_II_DEPTH_MS, CHORUS_II_RATE_HZ,
    CHORUS_LOWPASS_HZ, CHORUS_MAX_DELAY_MS, CHORUS_WET_GAIN,
};
use crate::delay::{flush, samples_for};
use crate::frame::SampleRate;
use crate::params::ChorusMode;
use crate::smoother::Smoother;
use std::f32::consts::TAU;

/// Margen de muestras de la línea (interpolación).
const LINE_MARGIN_SAMPLES: usize = 2;

/// Velocidad, retardo central y desviación (ms) de un modo encendido.
const fn mode_shape(mode: ChorusMode) -> Option<(f32, f32, f32)> {
    match mode {
        ChorusMode::Off => None,
        ChorusMode::One => Some((CHORUS_I_RATE_HZ, CHORUS_CENTER_MS, CHORUS_I_DEPTH_MS)),
        ChorusMode::Two => Some((CHORUS_II_RATE_HZ, CHORUS_CENTER_MS, CHORUS_II_DEPTH_MS)),
        ChorusMode::Both => Some((
            CHORUS_BOTH_RATE_HZ,
            CHORUS_BOTH_CENTER_MS,
            CHORUS_BOTH_DEPTH_MS,
        )),
    }
}

/// Lectura con interpolación lineal de la muestra escrita hace `delay` muestras.
fn read(buffer: &[f32], write: usize, delay: f32) -> f32 {
    let len = buffer.len();
    if len == 0 {
        return 0.0;
    }
    // Línea de pocos ms (< 2^24 muestras): exacta en f32.
    #[allow(clippy::cast_precision_loss)]
    let max = (len - LINE_MARGIN_SAMPLES) as f32;
    let delay = delay.clamp(1.0, max);
    let whole = delay.floor();
    let frac = delay - whole;
    // Acotado a la longitud de la línea: cabe en usize.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let whole = whole as usize;
    let at = |back: usize| {
        buffer
            .get((write + len - back % len) % len)
            .copied()
            .unwrap_or(0.0)
    };
    let a = at(whole);
    let b = at(whole + 1);
    a + (b - a) * frac
}

/// Chorus estéreo. [`Chorus::process`] devuelve la mezcla completa (seco + húmedo).
#[derive(Debug, Clone)]
pub struct Chorus {
    sample_rate: f32,
    left: Vec<f32>,
    right: Vec<f32>,
    write: usize,
    /// Fase del triángulo en `[0, 1)`.
    phase: f32,
    rate_hz: Smoother,
    center_ms: Smoother,
    depth_ms: Smoother,
    lowpass: f32,
    lp_l: f32,
    lp_r: f32,
    mix: Smoother,
    on: bool,
}

impl Chorus {
    /// Chorus con el modo dado y su búfer ya reservado (llamar antes de arrancar el audio).
    pub fn new(sample_rate: SampleRate, mode: ChorusMode) -> Self {
        let len = samples_for(sample_rate, CHORUS_MAX_DELAY_MS) + LINE_MARGIN_SAMPLES;
        let sr = sample_rate.as_f64();
        // Coeficiente en (0, 1) y frecuencia de muestreo acotada: exactos de sobra en f32.
        #[allow(clippy::cast_possible_truncation)]
        let (lowpass, sr32) = (
            (1.0 - (-f64::from(TAU * CHORUS_LOWPASS_HZ) / sr).exp()) as f32,
            sr as f32,
        );
        let (rate, center, depth) =
            mode_shape(mode).unwrap_or((CHORUS_I_RATE_HZ, CHORUS_CENTER_MS, CHORUS_I_DEPTH_MS));
        let on = mode != ChorusMode::Off;
        let s = |v: f32| Smoother::new(v, CHORUS_FADE_MS, sample_rate);
        Self {
            sample_rate: sr32,
            left: vec![0.0; len],
            right: vec![0.0; len],
            write: 0,
            phase: 0.0,
            rate_hz: s(rate),
            center_ms: s(center),
            depth_ms: s(depth),
            lowpass,
            lp_l: 0.0,
            lp_r: 0.0,
            mix: s(if on { 1.0 } else { 0.0 }),
            on,
        }
    }

    /// Cambia de modo (fundido de `CHORUS_FADE_MS`). Al apagar conserva la forma del modo
    /// anterior mientras se funde.
    pub fn set_mode(&mut self, mode: ChorusMode) {
        if let Some((rate, center, depth)) = mode_shape(mode) {
            if !self.is_running() {
                // Arranca desde bypass: la línea tiene datos viejos.
                self.left.fill(0.0);
                self.right.fill(0.0);
                self.lp_l = 0.0;
                self.lp_r = 0.0;
            }
            self.rate_hz.set_target(rate);
            self.center_ms.set_target(center);
            self.depth_ms.set_target(depth);
        }
        self.on = mode != ChorusMode::Off;
        self.mix.set_target(if self.on { 1.0 } else { 0.0 });
    }

    /// Asienta los parámetros (render offline).
    pub fn settle(&mut self) {
        self.rate_hz.settle();
        self.center_ms.settle();
        self.depth_ms.settle();
        self.mix.settle();
    }

    /// `true` si el chorus suena o se está fundiendo.
    pub fn is_running(&self) -> bool {
        self.on || !self.mix.is_settled() || self.mix.current() > 0.0
    }

    /// Procesa un frame. Apagado y asentado, devuelve la entrada sin tocarla (bypass exacto).
    pub fn process(&mut self, l: f32, r: f32) -> (f32, f32) {
        if !self.is_running() {
            return (l, r);
        }
        let len = self.left.len();
        if let Some(slot) = self.left.get_mut(self.write) {
            *slot = flush(l);
        }
        if let Some(slot) = self.right.get_mut(self.write) {
            *slot = flush(r);
        }
        let tri = 1.0 - 4.0 * (self.phase - 0.5).abs();
        self.phase += self.rate_hz.next_sample() / self.sample_rate;
        if self.phase >= 1.0 {
            self.phase -= 1.0;
        }
        let per_ms = self.sample_rate / 1_000.0;
        let center = self.center_ms.next_sample() * per_ms;
        let depth = self.depth_ms.next_sample() * per_ms * tri;
        let wet_l = read(&self.left, self.write, center + depth);
        let wet_r = read(&self.right, self.write, center - depth);
        self.lp_l = flush(self.lp_l + self.lowpass * (wet_l - self.lp_l));
        self.lp_r = flush(self.lp_r + self.lowpass * (wet_r - self.lp_r));
        self.write = (self.write + 1) % len.max(1);
        let m = self.mix.next_sample();
        let dry = 1.0 - m;
        let wet = m * CHORUS_WET_GAIN;
        (
            l * dry + (l + self.lp_l) * wet,
            r * dry + (r + self.lp_r) * wet,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sr() -> SampleRate {
        SampleRate::for_render(48_000).unwrap()
    }

    fn sine(i: usize) -> f32 {
        #[allow(clippy::cast_precision_loss)]
        let t = i as f32 / 48_000.0;
        (TAU * 330.0 * t).sin() * 0.5
    }

    #[test]
    fn off_is_an_exact_bypass() {
        let mut c = Chorus::new(sr(), ChorusMode::Off);
        assert!(!c.is_running());
        for x in [0.3, -0.7, 1e-3, 0.0] {
            assert_eq!(c.process(x, -x), (x, -x));
        }
    }

    #[test]
    fn every_mode_widens_a_mono_signal() {
        for mode in [ChorusMode::One, ChorusMode::Two, ChorusMode::Both] {
            let mut c = Chorus::new(sr(), mode);
            let mut diff = 0.0_f32;
            for i in 0..48_000 {
                let x = sine(i);
                let (l, r) = c.process(x, x);
                assert!(l.is_finite() && r.is_finite() && l.abs() < 2.0 && r.abs() < 2.0);
                diff = diff.max((l - r).abs());
            }
            assert!(diff > 0.01, "{mode:?}: L y R deben diferir ({diff})");
        }
    }

    #[test]
    fn turning_off_fades_then_bypasses() {
        let mut c = Chorus::new(sr(), ChorusMode::Two);
        let mut prev = 0.0_f32;
        let mut max_step = 0.0_f32;
        for i in 0..4_800 {
            prev = c.process(sine(i), sine(i)).0;
        }
        c.set_mode(ChorusMode::Off);
        for i in 4_800..48_000 {
            let (l, _) = c.process(sine(i), sine(i));
            max_step = max_step.max((l - prev).abs());
            prev = l;
        }
        assert!(max_step < 0.1, "sin saltos al apagar ({max_step})");
        assert!(!c.is_running());
        assert_eq!(c.process(0.25, 0.5), (0.25, 0.5));
    }

    #[test]
    fn delay_stays_inside_the_line() {
        for mode in ChorusMode::ALL {
            if let Some((_, center, depth)) = mode_shape(mode) {
                assert!(center - depth >= 0.5 && center + depth <= CHORUS_MAX_DELAY_MS - 0.5);
            }
        }
    }
}
