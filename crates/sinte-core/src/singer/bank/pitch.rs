//! Altura y marcas de período de un WAV del banco (research R5). Corre al cargar, fuera del
//! audio: reserva y tarda lo que haga falta.

use super::Mark;
use crate::constants::{PSOLA_MAX_F0_HZ, PSOLA_MIN_F0_HZ, PSOLA_UNVOICED_HOP_MS};

/// Frecuencia a la que se analiza la altura (se diezma la señal hasta acá).
const ANALYSIS_RATE_HZ: u32 = 8_000;
/// Umbral de YIN.
const YIN_THRESHOLD: f32 = 0.15;
/// Por debajo de esta fracción del pico del archivo, el tramo cuenta como silencio.
const SILENCE_RATIO: f32 = 0.02;

/// Altura por tramos de `hop` muestras (0 = sordo o silencio), con YIN sobre la señal diezmada.
pub fn yin_f0(samples: &[f32], rate_hz: u32, hop: usize) -> Vec<f32> {
    let hop = hop.max(1);
    let factor = (rate_hz / ANALYSIS_RATE_HZ).max(1) as usize;
    let low: Vec<f32> = samples
        .chunks(factor)
        .map(|c| c.iter().sum::<f32>() / to_f32(c.len()))
        .collect();
    let rate = to_f32(rate_hz as usize) / to_f32(factor);
    let tau_min = to_usize((rate / PSOLA_MAX_F0_HZ).floor().max(2.0));
    let tau_max = to_usize((rate / PSOLA_MIN_F0_HZ).ceil());
    let window = tau_max * 2;
    let peak = samples.iter().fold(0.0f32, |m, x| m.max(x.abs()));
    let frames = samples.len().div_ceil(hop);
    let mut diff = vec![0.0f32; tau_max + 1];
    (0..frames)
        .map(|f| {
            let center = f * hop / factor;
            let start = center.saturating_sub(window / 2);
            let Some(frame) = low.get(start..start + window + tau_max) else {
                return 0.0;
            };
            let rms =
                (frame.iter().take(window).map(|x| x * x).sum::<f32>() / to_f32(window)).sqrt();
            if rms < peak * SILENCE_RATIO {
                return 0.0;
            }
            yin_frame(frame, window, tau_min, tau_max, &mut diff).map_or(0.0, |tau| rate / tau)
        })
        .collect()
}

/// Período (en muestras diezmadas, con decimales) de un tramo, si es sonoro.
fn yin_frame(
    x: &[f32],
    window: usize,
    tau_min: usize,
    tau_max: usize,
    diff: &mut [f32],
) -> Option<f32> {
    for tau in 1..=tau_max {
        let mut sum = 0.0;
        for j in 0..window {
            let d = x.get(j)? - x.get(j + tau)?;
            sum += d * d;
        }
        *diff.get_mut(tau)? = sum;
    }
    // Diferencia acumulada normalizada.
    let mut running = 0.0;
    let mut best: Option<usize> = None;
    for tau in 1..=tau_max {
        let d = *diff.get(tau)?;
        running += d;
        let cmnd = if running > 0.0 {
            d * to_f32(tau) / running
        } else {
            1.0
        };
        *diff.get_mut(tau)? = cmnd;
    }
    let mut tau = tau_min;
    while tau < tau_max {
        if *diff.get(tau)? < YIN_THRESHOLD {
            while tau + 1 < tau_max && diff.get(tau + 1)? < diff.get(tau)? {
                tau += 1;
            }
            best = Some(tau);
            break;
        }
        tau += 1;
    }
    let tau = best?;
    // Interpolación parabólica.
    let (a, b, c) = (*diff.get(tau - 1)?, *diff.get(tau)?, *diff.get(tau + 1)?);
    let denom = a - 2.0 * b + c;
    let shift = if denom.abs() > f32::EPSILON {
        (0.5 * (a - c) / denom).clamp(-0.5, 0.5)
    } else {
        0.0
    };
    Some(to_f32(tau) + shift)
}

/// Marcas de período de un WAV: en las zonas sonoras, una por ciclo en el pico de la señal; en las
/// sordas, cada [`PSOLA_UNVOICED_HOP_MS`]. `f0` tiene un valor cada `hop` muestras. Las posiciones
/// se suman a `base` (el comienzo del WAV en las muestras del banco).
pub fn period_marks(samples: &[f32], rate_hz: u32, f0: &[f32], hop: usize, base: u32) -> Vec<Mark> {
    let hop = hop.max(1);
    let rate = to_f32(rate_hz as usize);
    let unvoiced = to_usize((rate * PSOLA_UNVOICED_HOP_MS / 1000.0).round()).max(1);
    let mut marks: Vec<(usize, bool)> = Vec::new();
    let mut pos = 0usize;
    let mut previous_voiced = false;
    while pos < samples.len() {
        let f = f0.get(pos / hop).copied().unwrap_or(0.0);
        if (PSOLA_MIN_F0_HZ..=PSOLA_MAX_F0_HZ).contains(&f) {
            let period = to_usize((rate / f).round().max(2.0));
            let (from, to) = if previous_voiced {
                (pos.saturating_sub(period / 4), pos + period / 4)
            } else {
                (pos, pos + period)
            };
            let peak = samples
                .get(from..to.min(samples.len()))
                .and_then(|s| {
                    s.iter()
                        .enumerate()
                        .max_by(|a, b| a.1.total_cmp(b.1))
                        .map(|(i, _)| from + i)
                })
                .unwrap_or(pos);
            let at = if marks.last().is_some_and(|(p, _)| peak <= *p) {
                pos
            } else {
                peak
            };
            marks.push((at, true));
            pos = at + period;
            previous_voiced = true;
        } else {
            marks.push((pos, false));
            pos += unvoiced;
            previous_voiced = false;
        }
    }
    marks.dedup_by_key(|(p, _)| *p);
    let mut out = Vec::with_capacity(marks.len());
    for (i, (p, voiced)) in marks.iter().enumerate() {
        let next = marks.get(i + 1).map_or(p + unvoiced, |(n, _)| *n);
        let period = u16::try_from(next.saturating_sub(*p).max(1)).unwrap_or(u16::MAX);
        let Ok(pos) = u32::try_from(*p) else { break };
        out.push(Mark {
            pos: base.saturating_add(pos),
            period,
            voiced: *voiced,
        });
    }
    out
}

/// `f32` ya redondeado, finito y no negativo (largos de análisis) a `usize`.
fn to_usize(v: f32) -> usize {
    // Valores acotados por las frecuencias de análisis: caben en usize.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let n = if v.is_finite() {
        v.max(0.0) as usize
    } else {
        0
    };
    n
}

/// `usize` chico (largo de ventana, frecuencia) a `f32`.
fn to_f32(n: usize) -> f32 {
    // Largos y frecuencias de análisis < 2^24: exactos en f32.
    #[allow(clippy::cast_precision_loss)]
    let v = n as f32;
    v
}

#[cfg(test)]
#[allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::indexing_slicing
)]
mod tests {
    use super::*;

    fn sine(f: f32, rate: u32, seconds: f32) -> Vec<f32> {
        let n = (rate as f32 * seconds) as usize;
        (0..n)
            .map(|i| (std::f32::consts::TAU * f * i as f32 / rate as f32).sin() * 0.5)
            .collect()
    }

    #[test]
    fn yin_finds_the_pitch() {
        for (f, rate) in [(110.0, 44_100), (220.0, 48_000), (440.0, 44_100)] {
            let x = sine(f, rate, 0.5);
            let curve = yin_f0(&x, rate, 256);
            let middle = &curve[curve.len() / 4..curve.len() * 3 / 4];
            for v in middle {
                assert!((v - f).abs() / f < 0.02, "{f}: {v}");
            }
        }
    }

    #[test]
    fn silence_and_noise_are_unvoiced() {
        let x = vec![0.0; 22_050];
        assert!(yin_f0(&x, 44_100, 256).iter().all(|v| *v == 0.0));
    }

    #[test]
    fn marks_follow_the_period() {
        let rate = 44_100;
        let x = sine(200.0, rate, 0.3);
        let f0 = vec![200.0; x.len() / 256 + 1];
        let marks = period_marks(&x, rate, &f0, 256, 1_000);
        let voiced: Vec<&Mark> = marks.iter().filter(|m| m.voiced).collect();
        assert!(voiced.len() > 50);
        for w in voiced.windows(2).skip(1) {
            let d = w[1].pos - w[0].pos;
            assert!((d as f32 - 220.5).abs() < 3.0, "{d}");
        }
        assert!(marks.iter().all(|m| m.pos >= 1_000));
        assert!(marks.windows(2).all(|w| w[0].pos < w[1].pos));
    }

    #[test]
    fn unvoiced_marks_are_regular() {
        let x = vec![0.1; 4_410];
        let marks = period_marks(&x, 44_100, &[0.0; 20], 256, 0);
        assert!(marks.iter().all(|m| !m.voiced));
        assert_eq!(marks[1].pos - marks[0].pos, 221);
    }
}
