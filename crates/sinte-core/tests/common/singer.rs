//! Utilidades de las pruebas de Sinte Voz: render offline de notas cantadas y medidas de
//! altura (autocorrelación) y formantes (LPC), sin dependencias nuevas.
#![allow(
    dead_code,
    clippy::many_single_char_names,
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss
)]

use sinte_core::singer::{
    Lyric, Singer, SingerParamId, SingerShared, SungNote, SungSyllable, analyze, lyric_link,
};
use sinte_core::{EngineMetrics, Note, ParamSource, SampleRate, StereoFrame};
use std::sync::Arc;

pub const SR: u32 = 48_000;

/// Nota de una partitura de prueba: (nota MIDI, inicio en s, duración en s).
pub type TestNote = (u8, f64, f64);

pub fn singer(sr: u32, set: &[(SingerParamId, f32)]) -> Singer {
    let shared = Arc::new(SingerShared::new(Arc::new(EngineMetrics::new())));
    for (id, v) in set {
        shared.params.set(*id, *v).unwrap();
    }
    let (_tx, link) = lyric_link();
    let mut s = Singer::new(
        SampleRate::for_render(sr).unwrap(),
        Arc::clone(&shared),
        link,
    );
    s.set_params_immediate(&shared.snapshot());
    s
}

pub fn syllables(text: &str) -> Vec<SungSyllable> {
    analyze(&Lyric::parse(text).unwrap()).unwrap().syllables
}

fn frames(sr: u32, seconds: f64) -> u64 {
    (seconds * f64::from(sr)).round() as u64
}

/// Renderiza notas con letra (agendadas con su tiempo exacto) y devuelve el canal izquierdo.
pub fn render_notes(
    sr: u32,
    set: &[(SingerParamId, f32)],
    text: &str,
    notes: &[TestNote],
    seconds: f64,
    block: usize,
) -> Vec<f32> {
    render_with_velocity(sr, set, text, notes, seconds, block, 100)
}

/// Como [`render_notes`], con otra velocidad.
pub fn render_with_velocity(
    sr: u32,
    set: &[(SingerParamId, f32)],
    text: &str,
    notes: &[TestNote],
    seconds: f64,
    block: usize,
    velocity: u8,
) -> Vec<f32> {
    let mut s = singer(sr, set);
    let sylls = if text.is_empty() {
        Vec::new()
    } else {
        syllables(text)
    };
    let total = frames(sr, seconds) as usize;
    let mut events: Vec<(u64, bool, usize)> = Vec::new();
    for (i, (_, start, len)) in notes.iter().enumerate() {
        events.push((frames(sr, *start), true, i));
        events.push((frames(sr, start + len), false, i));
    }
    // Note Off antes que Note On en el mismo frame (como la canción del Studio).
    events.sort_by_key(|(at, on, _)| (*at, *on));
    let mut out = Vec::with_capacity(total);
    let mut buf = vec![StereoFrame::SILENCE; block];
    let mut next_event = 0;
    let mut now: u64 = 0;
    let lookahead = frames(sr, 0.5);
    while out.len() < total {
        while let Some(&(at, on, i)) = events.get(next_event) {
            if at > now + lookahead {
                break;
            }
            let due = u32::try_from(at.saturating_sub(now)).unwrap();
            let note = Note::new(notes[i].0).unwrap();
            if on {
                s.schedule(
                    SungNote {
                        note,
                        velocity,
                        syllable: sylls.get(i).copied(),
                    },
                    due,
                );
            } else {
                s.schedule_off(note, due);
            }
            next_event += 1;
        }
        let n = block.min(total - out.len());
        s.render(&mut buf[..n]);
        out.extend(buf[..n].iter().map(|f| f.l));
        now += n as u64;
    }
    out
}

/// Frecuencia fundamental por autocorrelación normalizada en `[from, to)` s (50–1600 Hz).
pub fn pitch_hz(signal: &[f32], sr: u32, from: f64, to: f64) -> f64 {
    pitch_in(signal, sr, from, to, 50.0, 1600.0)
}

/// Como [`pitch_hz`], buscando solo entre `fmin` y `fmax` Hz.
pub fn pitch_in(signal: &[f32], sr: u32, from: f64, to: f64, fmin: f64, fmax: f64) -> f64 {
    let a = (from * f64::from(sr)) as usize;
    let b = (to * f64::from(sr)) as usize;
    let x: Vec<f64> = signal[a..b].iter().map(|v| f64::from(*v)).collect();
    let min_lag = (f64::from(sr) / fmax) as usize;
    let max_lag = ((f64::from(sr) / fmin) as usize).min(x.len() / 2);
    let ac = |lag: usize| -> f64 {
        let n = x.len() - lag;
        let mut num = 0.0;
        let mut e0 = 0.0;
        let mut e1 = 0.0;
        for i in 0..n {
            num += x[i] * x[i + lag];
            e0 += x[i] * x[i];
            e1 += x[i + lag] * x[i + lag];
        }
        num / (e0 * e1).sqrt().max(1e-12)
    };
    let values: Vec<f64> = (0..=max_lag + 1)
        .map(|l| if l < min_lag { 0.0 } else { ac(l) })
        .collect();
    let best = values[min_lag..=max_lag]
        .iter()
        .copied()
        .fold(0.0_f64, f64::max);
    // Primer pico que llega al 90 % del mejor (evita elegir múltiplos del periodo).
    let mut lag = min_lag;
    for l in min_lag + 1..max_lag {
        if values[l] >= 0.9 * best && values[l] >= values[l - 1] && values[l] >= values[l + 1] {
            lag = l;
            break;
        }
    }
    let (y0, y1, y2) = (values[lag - 1], values[lag], values[lag + 1]);
    let offset = 0.5 * (y0 - y2) / (y0 - 2.0 * y1 + y2);
    f64::from(sr) / (lag as f64 + offset)
}

/// Diferencia en cents.
pub fn cents(got: f64, want: f64) -> f64 {
    1200.0 * (got / want).log2()
}

/// RMS en `[from, to)` s.
pub fn rms(signal: &[f32], sr: u32, from: f64, to: f64) -> f64 {
    let a = (from * f64::from(sr)) as usize;
    let b = ((to * f64::from(sr)) as usize).min(signal.len());
    let s: f64 = signal[a..b].iter().map(|v| f64::from(*v).powi(2)).sum();
    (s / (b - a).max(1) as f64).sqrt()
}

/// Formantes F1 y F2 por LPC (Levinson-Durbin, orden 12) sobre `[from, to)` s, a 10 kHz.
pub fn formants(signal: &[f32], sr: u32, from: f64, to: f64) -> (f64, f64) {
    // Paso bajo por media móvil y diezmado a ~10 kHz.
    let factor = (sr / 10_000).max(1) as usize;
    let a = (from * f64::from(sr)) as usize;
    let b = (to * f64::from(sr)) as usize;
    let fs = f64::from(sr) / factor as f64;
    let mut x: Vec<f64> = signal[a..b]
        .chunks(factor)
        .map(|c| c.iter().map(|v| f64::from(*v)).sum::<f64>() / c.len() as f64)
        .collect();
    // Pre-énfasis y ventana de Hamming.
    for i in (1..x.len()).rev() {
        x[i] -= 0.97 * x[i - 1];
    }
    let n = x.len();
    for (i, v) in x.iter_mut().enumerate() {
        *v *= 0.54 - 0.46 * (std::f64::consts::TAU * i as f64 / (n - 1) as f64).cos();
    }
    let order = 12;
    let r: Vec<f64> = (0..=order)
        .map(|k| (0..n - k).map(|i| x[i] * x[i + k]).sum())
        .collect();
    let mut lpc = vec![0.0; order + 1];
    lpc[0] = 1.0;
    let mut err = r[0];
    for i in 1..=order {
        let mut acc = r[i];
        for j in 1..i {
            acc += lpc[j] * r[i - j];
        }
        let k = -acc / err;
        let prev = lpc.clone();
        for j in 1..i {
            lpc[j] = prev[j] + k * prev[i - j];
        }
        lpc[i] = k;
        err *= 1.0 - k * k;
    }
    // Picos del espectro de la envolvente LPC (barrido fino).
    let spectrum = |f: f64| -> f64 {
        let w = std::f64::consts::TAU * f / fs;
        let (mut re, mut im) = (0.0, 0.0);
        for (k, c) in lpc.iter().enumerate() {
            re += c * (w * k as f64).cos();
            im -= c * (w * k as f64).sin();
        }
        1.0 / (re * re + im * im)
    };
    let step = 5.0;
    let freqs: Vec<f64> = (40..((fs / 2.0 - 100.0) / step) as usize)
        .map(|i| i as f64 * step)
        .collect();
    let mags: Vec<f64> = freqs.iter().map(|f| spectrum(*f)).collect();
    let mut peaks = Vec::new();
    for i in 1..mags.len() - 1 {
        if mags[i] > mags[i - 1] && mags[i] > mags[i + 1] {
            peaks.push(freqs[i]);
        }
    }
    (
        peaks.first().copied().unwrap_or(0.0),
        peaks.get(1).copied().unwrap_or(0.0),
    )
}

/// Energía relativa por encima de `hz` (filtro de primera diferencia repetido: aproximación).
pub fn brightness(signal: &[f32], sr: u32, from: f64, to: f64) -> f64 {
    let a = (from * f64::from(sr)) as usize;
    let b = (to * f64::from(sr)) as usize;
    let x = &signal[a..b];
    let total: f64 = x.iter().map(|v| f64::from(*v).powi(2)).sum();
    let diff: f64 = x.windows(2).map(|w| f64::from(w[1] - w[0]).powi(2)).sum();
    diff / total.max(1e-12)
}

/// Periodicidad: máximo de la autocorrelación normalizada entre 50 y 1600 Hz.
pub fn periodicity(signal: &[f32], sr: u32, from: f64, to: f64) -> f64 {
    let a = (from * f64::from(sr)) as usize;
    let b = (to * f64::from(sr)) as usize;
    let x: Vec<f64> = signal[a..b].iter().map(|v| f64::from(*v)).collect();
    let mut best: f64 = 0.0;
    for lag in (sr / 1600) as usize..(sr / 50) as usize {
        let n = x.len() - lag;
        let (mut num, mut e0, mut e1) = (0.0, 0.0, 0.0);
        for i in 0..n {
            num += x[i] * x[i + lag];
            e0 += x[i] * x[i];
            e1 += x[i + lag] * x[i + lag];
        }
        best = best.max(num / (e0 * e1).sqrt().max(1e-12));
    }
    best
}
