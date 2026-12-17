//! Cuerda pulsada de Karplus-Strong (spec 021): una línea de retardo realimentada por canal en
//! la que circula una ráfaga de ruido corta (la púa). Un promedio de dos puntos en el lazo
//! apaga antes los armónicos agudos que la fundamental, y un paso todo de primer orden afina el
//! largo fraccionario del lazo.
//!
//! Las líneas se reservan en [`StereoString::new`]; el resto es RT-safe (Principio I): sin
//! reservas, sin locks y sin caminos de panic.

use crate::constants::{
    MAX_FREQUENCY_RATIO, PLUCK_DAMPING_BRIGHT, PLUCK_DAMPING_DARK, PLUCK_DECAY_BRIGHT_S,
    PLUCK_DECAY_DARK_S, PLUCK_LIMIT, PLUCK_MIN_HZ, PLUCK_OUTPUT_GAIN, PLUCK_PICK_BRIGHT,
    PLUCK_PICK_DARK,
};
use crate::frame::{SampleRate, StereoFrame};
use crate::noise::Noise;
use std::f64::consts::TAU;

/// Muestras de margen de la línea por encima del periodo más largo.
const LINE_MARGIN_SAMPLES: usize = 2;
/// Retardo mínimo del paso todo (estable y casi plano en fase con `Δ ∈ [0,5, 1,5)`).
const MIN_ALLPASS_DELAY: f64 = 0.5;
/// Nivel en dB que define el T60.
const T60_DB: f64 = -60.0;

/// Coeficientes de un canal para una frecuencia y un TONE.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Tuning {
    /// Parte entera del retardo de la línea (≥ 1).
    delay: usize,
    /// Coeficiente del paso todo.
    allpass: f32,
    /// Peso de la muestra anterior en el promedio.
    damping: f32,
    /// Ganancia por vuelta del lazo.
    gain: f32,
}

/// Interpola linealmente entre `dark` (TONE 0) y `bright` (TONE 1).
fn by_tone(tone: f64, dark: f64, bright: f64) -> f64 {
    dark + tone * (bright - dark)
}

/// Satura la frecuencia de la cuerda a `[PLUCK_MIN_HZ, MAX_FREQUENCY_RATIO · fs]`.
fn string_frequency(frequency_hz: f64, sample_rate_hz: f64) -> f64 {
    let max = (MAX_FREQUENCY_RATIO * sample_rate_hz).max(PLUCK_MIN_HZ);
    if frequency_hz.is_finite() {
        frequency_hz.clamp(PLUCK_MIN_HZ, max)
    } else {
        PLUCK_MIN_HZ
    }
}

/// Retardo de fase (muestras) del promedio `(1 − c) + c·z⁻¹` en la pulsación `omega`.
fn damping_delay(damping: f64, omega: f64) -> f64 {
    let phase = (damping * omega.sin()).atan2((1.0 - damping) + damping * omega.cos());
    phase / omega
}

/// Coeficientes del lazo: su largo total en la fundamental es `fs / f`.
fn tuning(frequency_hz: f64, sample_rate_hz: f64, tone: f32) -> Tuning {
    let f = string_frequency(frequency_hz, sample_rate_hz);
    let tone = f64::from(tone).clamp(0.0, 1.0);
    let damping = by_tone(tone, PLUCK_DAMPING_DARK, PLUCK_DAMPING_BRIGHT);
    let t60 = by_tone(tone, PLUCK_DECAY_DARK_S, PLUCK_DECAY_BRIGHT_S);
    let gain = 10f64.powf(T60_DB / 20.0 / (t60 * f));
    let rest = sample_rate_hz / f - damping_delay(damping, TAU * f / sample_rate_hz);
    let whole = (rest - MIN_ALLPASS_DELAY).floor().max(1.0);
    let fraction = rest - whole;
    let allpass = (1.0 - fraction) / (1.0 + fraction);
    to_tuning(whole, allpass, damping, gain)
}

/// Único punto de conversión de los coeficientes `f64` a los tipos del lazo.
fn to_tuning(whole: f64, allpass: f64, damping: f64, gain: f64) -> Tuning {
    // `whole` es un entero en [1, fs / PLUCK_MIN_HZ] (≤ 19 200 a 384 kHz): cabe en usize. Los
    // coeficientes están en (−1, 1]: f32 los representa de sobra.
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_precision_loss
    )]
    let tuning = Tuning {
        delay: whole as usize,
        allpass: allpass as f32,
        damping: damping as f32,
        gain: gain as f32,
    };
    tuning
}

/// Coeficiente del paso bajo de la púa para un TONE.
fn pick_coefficient(tone: f32) -> f32 {
    let tone = tone.clamp(0.0, 1.0);
    PLUCK_PICK_DARK + tone * (PLUCK_PICK_BRIGHT - PLUCK_PICK_DARK)
}

/// Un canal de la cuerda.
#[derive(Debug, Clone)]
pub struct PluckedString {
    line: Vec<f32>,
    write: usize,
    tuning: Tuning,
    allpass_in: f32,
    allpass_out: f32,
    previous: f32,
}

impl PluckedString {
    /// Cuerda en silencio con su línea reservada para `PLUCK_MIN_HZ` (llamar antes del audio).
    pub fn new(sample_rate: SampleRate) -> Self {
        let sr = sample_rate.as_f64();
        let longest = tuning(PLUCK_MIN_HZ, sr, 0.0).delay;
        Self {
            line: vec![0.0; longest + LINE_MARGIN_SAMPLES],
            write: 0,
            tuning: tuning(PLUCK_MIN_HZ, sr, 0.0),
            allpass_in: 0.0,
            allpass_out: 0.0,
            previous: 0.0,
        }
    }

    /// Ajusta el lazo a `frequency_hz` (saturada a `PLUCK_MIN_HZ..`) con el TONE dado.
    pub fn tune(&mut self, frequency_hz: f64, sample_rate_hz: f64, tone: f32) {
        let mut t = tuning(frequency_hz, sample_rate_hz, tone);
        // La línea se reservó para la frecuencia mínima: nunca se lee fuera de ella.
        t.delay = t.delay.min(self.line.len().saturating_sub(1)).max(1);
        self.tuning = t;
    }

    /// Vacía la línea y el estado de los filtros.
    pub fn clear(&mut self) {
        self.line.fill(0.0);
        self.allpass_in = 0.0;
        self.allpass_out = 0.0;
        self.previous = 0.0;
    }

    /// Posición de la muestra escrita hace `back` muestras.
    fn slot(&self, back: usize) -> usize {
        let len = self.line.len().max(1);
        (self.write + len - back % len) % len
    }

    /// Suma la púa (ruido blanco por un paso bajo de coeficiente `pick`, sin continua) a lo
    /// que se va a leer durante el próximo periodo.
    pub fn excite(&mut self, noise: &mut Noise, pick: f32) {
        let delay = self.tuning.delay;
        let pick = pick.clamp(f32::EPSILON, 1.0);
        // Ganancia que devuelve al ruido filtrado la potencia del ruido sin filtrar.
        let level = ((2.0 - pick) / pick).sqrt();
        let (mut lowpass, mut sum) = (0.0f32, 0.0f32);
        for i in 0..delay {
            lowpass += pick * (noise.next_bipolar() - lowpass);
            let at = self.slot(delay - i);
            if let Some(v) = self.line.get_mut(at) {
                *v += lowpass * level;
                sum += lowpass * level;
            }
        }
        // `delay` ≤ largo de la línea: exacto en f32.
        #[allow(clippy::cast_precision_loss)]
        let mean = sum / delay.max(1) as f32;
        for i in 0..delay {
            let at = self.slot(delay - i);
            if let Some(v) = self.line.get_mut(at) {
                *v = (*v - mean).clamp(-PLUCK_LIMIT, PLUCK_LIMIT);
            }
        }
    }

    /// Siguiente muestra de la cuerda.
    pub fn tick(&mut self) -> f32 {
        let t = self.tuning;
        let x = self.line.get(self.slot(t.delay)).copied().unwrap_or(0.0);
        let ap = t.allpass * (x - self.allpass_out) + self.allpass_in;
        self.allpass_in = x;
        self.allpass_out = ap;
        let y = (t.gain * ((1.0 - t.damping) * ap + t.damping * self.previous))
            .clamp(-PLUCK_LIMIT, PLUCK_LIMIT);
        self.previous = ap;
        if let Some(v) = self.line.get_mut(self.write) {
            *v = y;
        }
        self.write = (self.write + 1) % self.line.len().max(1);
        y
    }
}

/// Cuerda estéreo: un canal por lado (DETUNE, vibrato) con la misma púa.
#[derive(Debug, Clone)]
pub struct StereoString {
    left: PluckedString,
    right: PluckedString,
    pick: f32,
    /// Púa pendiente: `Some(true)` si la voz arranca desde silencio.
    pending: Option<bool>,
    /// `true` mientras la cuerda vibra con la forma PLUCK elegida.
    live: bool,
}

impl StereoString {
    /// Cuerda estéreo en silencio, con sus líneas reservadas (llamar antes del audio).
    pub fn new(sample_rate: SampleRate) -> Self {
        Self {
            left: PluckedString::new(sample_rate),
            right: PluckedString::new(sample_rate),
            pick: pick_coefficient(0.0),
            pending: None,
            live: false,
        }
    }

    /// Ajusta ambos canales a sus frecuencias con el TONE dado.
    pub fn tune(&mut self, frequency_l: f64, frequency_r: f64, sample_rate_hz: f64, tone: f32) {
        self.left.tune(frequency_l, sample_rate_hz, tone);
        self.right.tune(frequency_r, sample_rate_hz, tone);
        self.pick = pick_coefficient(tone);
    }

    /// Pulsa la cuerda en la próxima muestra. Desde silencio la línea se vacía antes; si no,
    /// la púa se suma a lo que ya vibra.
    pub fn pluck(&mut self, from_silence: bool) {
        self.pending = Some(from_silence || self.pending == Some(true));
    }

    /// La forma de onda no es PLUCK: se olvida la púa pendiente y la próxima vaciará la línea.
    pub fn mute(&mut self) {
        self.pending = None;
        self.live = false;
    }

    /// Siguiente frame de la cuerda (ya con su ganancia de salida).
    pub fn next(&mut self, noise: &mut Noise) -> StereoFrame {
        if let Some(from_silence) = self.pending.take() {
            if from_silence || !self.live {
                self.left.clear();
                self.right.clear();
            }
            // Misma púa en ambos canales: el derecho repite la secuencia del izquierdo.
            let mut same = noise.clone();
            self.left.excite(&mut same, self.pick);
            self.right.excite(noise, self.pick);
            self.live = true;
        }
        StereoFrame::new(
            self.left.tick() * PLUCK_OUTPUT_GAIN,
            self.right.tick() * PLUCK_OUTPUT_GAIN,
        )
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

    const SR: u32 = 48_000;

    fn sr(hz: u32) -> SampleRate {
        SampleRate::for_render(hz).unwrap()
    }

    /// Cuerda de un canal afinada y pulsada.
    fn plucked(frequency: f64, tone: f32, rate: u32, seed: u64) -> PluckedString {
        let mut s = PluckedString::new(sr(rate));
        s.tune(frequency, f64::from(rate), tone);
        s.excite(&mut Noise::new(seed), pick_coefficient(tone));
        s
    }

    fn render(s: &mut PluckedString, n: usize) -> Vec<f32> {
        (0..n).map(|_| s.tick()).collect()
    }

    /// Frecuencia fundamental por autocorrelación con interpolación parabólica.
    fn pitch_hz(x: &[f32], rate: f64, expected: f64) -> f64 {
        let lag0 = rate / expected;
        let lo = (lag0 * 0.8) as usize;
        let hi = (lag0 * 1.25) as usize;
        let ac = |lag: usize| -> f64 {
            x.iter()
                .zip(&x[lag..])
                .map(|(a, b)| f64::from(*a) * f64::from(*b))
                .sum()
        };
        let values: Vec<f64> = (lo - 1..=hi + 1).map(ac).collect();
        let (best, _) = values
            .iter()
            .enumerate()
            .skip(1)
            .take(values.len() - 2)
            .fold(
                (1, f64::MIN),
                |acc, (i, v)| if *v > acc.1 { (i, *v) } else { acc },
            );
        let (a, b, c) = (values[best - 1], values[best], values[best + 1]);
        let offset = 0.5 * (a - c) / (a - 2.0 * b + c);
        rate / ((lo - 1 + best) as f64 + offset)
    }

    fn cents(measured: f64, expected: f64) -> f64 {
        1200.0 * (measured / expected).log2()
    }

    fn rms(x: &[f32]) -> f64 {
        (x.iter().map(|v| f64::from(*v).powi(2)).sum::<f64>() / x.len() as f64).sqrt()
    }

    #[test]
    fn plays_in_tune() {
        for rate in [44_100, 48_000] {
            for (f, tone) in [
                (220.0, 0.5),
                (440.0, 0.5),
                (440.0, 0.0),
                (523.25, 1.0),
                (1046.5, 0.5),
                (2093.0, 1.0),
            ] {
                let mut s = plucked(f, tone, rate, 3);
                let x = render(&mut s, rate as usize / 2);
                let tail = &x[rate as usize / 10..];
                let error = cents(pitch_hz(tail, f64::from(rate), f), f);
                assert!(
                    error.abs() < 5.0,
                    "{f} Hz a {rate} Hz, TONE {tone}: {error:.2} cents"
                );
            }
        }
    }

    /// Brillo: energía de la derivada frente a la de la señal (crece con los agudos).
    fn brightness(x: &[f32]) -> f64 {
        let diff: Vec<f32> = x.windows(2).map(|w| w[1] - w[0]).collect();
        rms(&diff) / rms(x)
    }

    #[test]
    fn highs_fade_before_the_fundamental() {
        let mut s = plucked(220.0, 0.5, SR, 5);
        let x = render(&mut s, SR as usize);
        let window = SR as usize / 20;
        let early = brightness(&x[..window]);
        let late = brightness(&x[SR as usize / 2..SR as usize / 2 + window]);
        assert!(late < 0.6 * early, "temprano {early:.4}, tarde {late:.4}");
    }

    #[test]
    fn bright_tone_is_brighter_and_longer() {
        let window = SR as usize / 20;
        let measure = |tone: f32| {
            let mut s = plucked(196.0, tone, SR, 9);
            let x = render(&mut s, SR as usize * 2);
            let early = &x[..window];
            (
                brightness(early),
                rms(&x[SR as usize * 3 / 2..]) / rms(early),
            )
        };
        let (dark_b, dark_s) = measure(0.0);
        let (bright_b, bright_s) = measure(1.0);
        assert!(
            bright_b > 1.5 * dark_b,
            "brillo {dark_b:.4} → {bright_b:.4}"
        );
        assert!(
            bright_s > 2.0 * dark_s,
            "sustain {dark_s:.4} → {bright_s:.4}"
        );
    }

    #[test]
    fn the_pick_leaves_no_dc() {
        for (f, tone) in [(110.0, 0.0), (880.0, 1.0)] {
            let mut s = plucked(f, tone, SR, 11);
            let x = render(&mut s, SR as usize / 2);
            let mean = x.iter().map(|v| f64::from(*v)).sum::<f64>() / x.len() as f64;
            assert!(mean.abs() < 1e-3, "{f} Hz: continua {mean}");
            assert!(rms(&x[..1_000]) > 0.1, "{f} Hz casi en silencio");
        }
    }

    #[test]
    fn low_notes_stop_at_the_minimum_and_bad_input_is_safe() {
        let rate = f64::from(SR);
        let mut low = plucked(5.0, 1.0, SR, 2);
        let x = render(&mut low, SR as usize);
        let measured = pitch_hz(&x[SR as usize / 4..], rate, PLUCK_MIN_HZ);
        assert!(cents(measured, PLUCK_MIN_HZ).abs() < 5.0, "{measured}");
        for f in [f64::NAN, f64::INFINITY, -3.0, 1e9] {
            let mut s = plucked(f, 0.5, SR, 2);
            assert!(render(&mut s, 2_000).iter().all(|v| v.is_finite()));
        }
    }

    #[test]
    fn output_stays_bounded_with_repeated_plucks() {
        let mut s = StereoString::new(sr(SR));
        let mut noise = Noise::new(4);
        for i in 0..200 {
            let f = 30.0 + 47.0 * f64::from(i % 40);
            s.tune(f, f * 1.01, f64::from(SR), (i % 5) as f32 / 4.0);
            s.pluck(false);
            for _ in 0..97 {
                let frame = s.next(&mut noise);
                assert!(frame.l.is_finite() && frame.r.is_finite());
                assert!(frame.l.abs() <= PLUCK_LIMIT && frame.r.abs() <= PLUCK_LIMIT);
            }
        }
    }

    #[test]
    fn same_pick_on_both_sides_and_detune_splits_them() {
        let rate = f64::from(SR);
        let mut s = StereoString::new(sr(SR));
        s.tune(330.0, 330.0, rate, 0.5);
        s.pluck(true);
        let mut noise = Noise::new(6);
        for _ in 0..2_000 {
            let f = s.next(&mut noise);
            assert_eq!(f.l, f.r);
        }
        let mut d = StereoString::new(sr(SR));
        d.tune(330.0, 332.0, rate, 0.5);
        d.pluck(true);
        let mut noise = Noise::new(6);
        let differs = (0..4_000).any(|_| {
            let f = d.next(&mut noise);
            (f.l - f.r).abs() > 1e-3
        });
        assert!(differs);
    }

    #[test]
    fn replucking_adds_to_the_vibration_and_from_silence_starts_over() {
        let rate = f64::from(SR);
        let fresh = || {
            let mut s = StereoString::new(sr(SR));
            s.tune(247.0, 247.0, rate, 0.5);
            s
        };
        let run = |s: &mut StereoString, noise: &mut Noise, n: usize| -> Vec<f32> {
            (0..n).map(|_| s.next(noise).l).collect()
        };
        let mut reference = fresh();
        reference.pluck(true);
        let expected = run(&mut reference, &mut Noise::new(8), 500);

        let mut s = fresh();
        let mut noise = Noise::new(1);
        s.pluck(true);
        run(&mut s, &mut noise, 300);
        s.pluck(true);
        assert_eq!(
            run(&mut s, &mut Noise::new(8), 500),
            expected,
            "desde silencio"
        );

        let mut s = fresh();
        s.pluck(true);
        run(&mut s, &mut Noise::new(1), 300);
        s.pluck(false);
        assert_ne!(run(&mut s, &mut Noise::new(8), 500), expected, "se suma");
    }

    #[test]
    fn mute_drops_the_pending_pick_and_clears_on_the_next() {
        let mut s = StereoString::new(sr(SR));
        s.tune(440.0, 440.0, f64::from(SR), 0.5);
        s.pluck(true);
        s.mute();
        let mut noise = Noise::new(1);
        assert_eq!(s.next(&mut noise), StereoFrame::SILENCE);
        s.pluck(false);
        assert!((0..500).any(|_| s.next(&mut noise).l != 0.0));
    }

    #[test]
    fn conversion_keeps_the_values() {
        let t = to_tuning(109.0, -0.25, 0.3, 0.999);
        assert_eq!(t.delay, 109);
        assert!((t.allpass + 0.25).abs() < 1e-7);
        assert!((t.damping - 0.3).abs() < 1e-7 && (t.gain - 0.999).abs() < 1e-7);
        let t = tuning(440.0, 48_000.0, 0.5);
        assert!(t.delay >= 1 && t.allpass.abs() <= 1.0 / 3.0 + 1e-6 && t.gain < 1.0);
    }
}
