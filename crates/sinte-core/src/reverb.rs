//! Reverb estéreo tipo Freeverb (spec 006; algoritmo de Jezar, dominio público):
//! 8 filtros comb con amortiguación en paralelo + 4 allpass en serie por canal.
//!
//! Los búferes se reservan en [`Reverb::new`]; el procesado es RT-safe (Principio I).

use crate::constants::{EFFECT_SILENCE_THRESHOLD, PARAM_SMOOTHING_MS};
use crate::delay::flush;
use crate::frame::SampleRate;
use crate::smoother::Smoother;

/// Longitudes de los comb (muestras a 44,1 kHz).
const COMB_TUNING: [usize; 8] = [1116, 1188, 1277, 1356, 1422, 1491, 1557, 1617];
/// Longitudes de los allpass (muestras a 44,1 kHz).
const ALLPASS_TUNING: [usize; 4] = [556, 441, 341, 225];
/// Desplazamiento del canal derecho (decorrelación estéreo), en muestras a 44,1 kHz.
const STEREO_SPREAD: usize = 23;
/// Frecuencia de muestreo de referencia de las afinaciones, en Hz.
const TUNING_RATE_HZ: f64 = 44_100.0;
/// Ganancia de entrada (la suma de 8 comb resuena mucho).
const INPUT_GAIN: f32 = 0.015;
/// Realimentación de los comb: `SIZE · ESCALA + DESPLAZAMIENTO` (≤ 0,98: estable).
const ROOM_SCALE: f32 = 0.28;
/// Realimentación mínima de los comb.
const ROOM_OFFSET: f32 = 0.7;
/// Amortiguación de los comb: `DAMP · ESCALA`.
const DAMP_SCALE: f32 = 0.4;
/// Realimentación de los allpass.
const ALLPASS_FEEDBACK: f32 = 0.5;

/// Longitud escalada a la frecuencia de muestreo (≥ 1).
fn scaled(len: usize, sample_rate: SampleRate) -> usize {
    let ratio = sample_rate.as_f64() / TUNING_RATE_HZ;
    // Longitudes pequeñas (< 2^16) y positivas: el redondeo cabe en usize.
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_precision_loss
    )]
    let samples = (len as f64 * ratio).round().max(1.0) as usize;
    samples
}

/// Filtro comb con paso bajo en la realimentación.
#[derive(Debug, Clone)]
struct Comb {
    buffer: Vec<f32>,
    index: usize,
    store: f32,
}

impl Comb {
    fn new(len: usize) -> Self {
        Self {
            buffer: vec![0.0; len.max(1)],
            index: 0,
            store: 0.0,
        }
    }

    fn process(&mut self, input: f32, feedback: f32, damp: f32) -> f32 {
        let output = self.buffer.get(self.index).copied().unwrap_or(0.0);
        self.store = flush(output * (1.0 - damp) + self.store * damp);
        if let Some(slot) = self.buffer.get_mut(self.index) {
            *slot = flush(input + self.store * feedback);
        }
        self.index = (self.index + 1) % self.buffer.len();
        output
    }
}

/// Filtro allpass de Schroeder.
#[derive(Debug, Clone)]
struct Allpass {
    buffer: Vec<f32>,
    index: usize,
}

impl Allpass {
    fn new(len: usize) -> Self {
        Self {
            buffer: vec![0.0; len.max(1)],
            index: 0,
        }
    }

    fn process(&mut self, input: f32) -> f32 {
        let buffered = self.buffer.get(self.index).copied().unwrap_or(0.0);
        if let Some(slot) = self.buffer.get_mut(self.index) {
            *slot = flush(input + buffered * ALLPASS_FEEDBACK);
        }
        self.index = (self.index + 1) % self.buffer.len();
        buffered - input
    }
}

/// Un canal: comb en paralelo y allpass en serie.
#[derive(Debug, Clone)]
struct Channel {
    combs: [Comb; 8],
    allpasses: [Allpass; 4],
}

impl Channel {
    fn new(sample_rate: SampleRate, spread: usize) -> Self {
        Self {
            combs: COMB_TUNING.map(|len| Comb::new(scaled(len + spread, sample_rate))),
            allpasses: ALLPASS_TUNING.map(|len| Allpass::new(scaled(len + spread, sample_rate))),
        }
    }

    fn process(&mut self, input: f32, feedback: f32, damp: f32) -> f32 {
        let mut out: f32 = self
            .combs
            .iter_mut()
            .map(|comb| comb.process(input, feedback, damp))
            .sum();
        for allpass in &mut self.allpasses {
            out = allpass.process(out);
        }
        out
    }
}

/// Reverb estéreo. [`Reverb::process`] devuelve solo la señal húmeda.
#[derive(Debug, Clone)]
pub struct Reverb {
    left: Channel,
    right: Channel,
    size: Smoother,
    damp: Smoother,
    tail_samples: usize,
    quiet_samples: usize,
}

impl Reverb {
    /// Reverb en silencio (reserva sus búferes: llamar antes de arrancar el audio).
    pub fn new(sample_rate: SampleRate, size: f32, damp: f32) -> Self {
        let longest_comb = COMB_TUNING.iter().max().copied().unwrap_or(0) + STEREO_SPREAD;
        let allpasses: usize = ALLPASS_TUNING.iter().sum::<usize>() + 4 * STEREO_SPREAD;
        let tail_samples = scaled(2 * longest_comb + allpasses, sample_rate);
        Self {
            left: Channel::new(sample_rate, 0),
            right: Channel::new(sample_rate, STEREO_SPREAD),
            size: Smoother::new(unit(size), PARAM_SMOOTHING_MS, sample_rate),
            damp: Smoother::new(unit(damp), PARAM_SMOOTHING_MS, sample_rate),
            tail_samples,
            quiet_samples: tail_samples,
        }
    }

    /// Tamaño de la sala `0..=1` (realimentación de los comb).
    pub fn set_size(&mut self, size: f32) {
        self.size.set_target(unit(size));
    }

    /// Amortiguación de agudos `0..=1`.
    pub fn set_damp(&mut self, damp: f32) {
        self.damp.set_target(unit(damp));
    }

    /// Asienta los parámetros (render offline).
    pub fn settle(&mut self) {
        self.size.settle();
        self.damp.settle();
    }

    /// `true` si la cola es inaudible (−120 dB) desde hace al menos dos vueltas del comb
    /// más largo.
    pub fn is_silent(&self) -> bool {
        self.quiet_samples >= self.tail_samples
    }

    /// Procesa un frame y devuelve la reverb (sin la señal seca).
    pub fn process(&mut self, l: f32, r: f32) -> (f32, f32) {
        let feedback = self.size.next_sample() * ROOM_SCALE + ROOM_OFFSET;
        let damp = self.damp.next_sample() * DAMP_SCALE;
        let input = (l + r) * INPUT_GAIN;
        let wet_l = self.left.process(input, feedback, damp);
        let wet_r = self.right.process(input, feedback, damp);
        let loud = wet_l.abs().max(wet_r.abs()).max(input.abs());
        self.quiet_samples = if loud < EFFECT_SILENCE_THRESHOLD {
            self.quiet_samples.saturating_add(1)
        } else {
            0
        };
        (wet_l, wet_r)
    }
}

fn unit(x: f32) -> f32 {
    if x.is_finite() {
        x.clamp(0.0, 1.0)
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

    /// Energía de la respuesta al impulso por bloques de 100 ms.
    fn energy_blocks(reverb: &mut Reverb, seconds: usize) -> Vec<f32> {
        let mut blocks = Vec::new();
        let mut acc = 0.0;
        for i in 0..seconds * 48_000 {
            let x = if i == 0 { 1.0 } else { 0.0 };
            let (l, r) = reverb.process(x, x);
            acc += l * l + r * r;
            if (i + 1) % 4_800 == 0 {
                blocks.push(acc);
                acc = 0.0;
            }
        }
        blocks
    }

    #[test]
    fn tail_decays_and_ends_in_silence() {
        let mut reverb = Reverb::new(sr(), 0.5, 0.5);
        let e = energy_blocks(&mut reverb, 12);
        assert!(e[1] > 0.0, "hay cola");
        assert!(e[10] < e[1] * 0.1, "decae");
        assert!(reverb.is_silent(), "a los 12 s está en silencio");
    }

    #[test]
    fn bigger_rooms_ring_longer() {
        let small = energy_blocks(&mut Reverb::new(sr(), 0.1, 0.5), 3);
        let big = energy_blocks(&mut Reverb::new(sr(), 1.0, 0.5), 3);
        assert!(big[20] > small[20] * 10.0, "{} vs {}", big[20], small[20]);
    }

    #[test]
    fn output_is_stereo_decorrelated_and_bounded() {
        let mut reverb = Reverb::new(sr(), 1.0, 0.0);
        let mut differs = false;
        for i in 0..96_000 {
            #[allow(clippy::cast_precision_loss)]
            let x = ((i as f32) * 0.05).sin();
            let (l, r) = reverb.process(x, x);
            assert!(l.is_finite() && r.is_finite() && l.abs() < 4.0 && r.abs() < 4.0);
            differs |= (l - r).abs() > 1e-3;
        }
        assert!(differs, "L y R distintos");
    }

    #[test]
    fn tunings_scale_with_sample_rate() {
        assert_eq!(scaled(1116, SampleRate::for_render(44_100).unwrap()), 1116);
        assert_eq!(scaled(1116, SampleRate::for_render(88_200).unwrap()), 2232);
        assert!(
            Reverb::new(sr(), 0.5, 0.5).is_silent(),
            "empieza en silencio"
        );
    }
}
