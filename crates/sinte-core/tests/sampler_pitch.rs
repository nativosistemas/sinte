//! Integración: afinación del sampler (spec 014, Historia 1, SC-1401).
#![allow(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss
)]

use sinte_core::sampler::{Channels, SampleBuffer, Sampler, SamplerParamId, SamplerShared};
use sinte_core::{EngineMetrics, Note, NoteEvent, ParamSource, SampleRate, StereoFrame};
use std::sync::Arc;

const OUT_HZ: u32 = 48_000;

/// Seno de `freq_hz` de `seconds` segundos a `rate_hz`.
fn sine(freq_hz: f64, rate_hz: u32, seconds: f64) -> Arc<SampleBuffer> {
    let frames = (f64::from(rate_hz) * seconds) as usize;
    let data: Vec<f32> = (0..frames)
        .map(|i| {
            (std::f64::consts::TAU * freq_hz * i as f64 / f64::from(rate_hz)).sin() as f32 * 0.5
        })
        .collect();
    Arc::new(SampleBuffer::new(Channels::Mono, rate_hz, data.into()).unwrap())
}

fn sampler(buffer: Arc<SampleBuffer>, set: &[(SamplerParamId, f32)]) -> Sampler {
    let shared = Arc::new(SamplerShared::new(Arc::new(EngineMetrics::new())));
    for (id, value) in set {
        shared.params.set(*id, *value).unwrap();
    }
    let (mut s, _link) = Sampler::new(SampleRate::for_render(OUT_HZ).unwrap(), shared.clone());
    s.set_params_immediate(&shared.snapshot());
    s.set_sample_immediate(Some(buffer), 1);
    s
}

/// Renderiza la nota hasta que el sampler calla (máximo `max_frames`).
fn play(s: &mut Sampler, note: u8, max_frames: usize) -> Vec<f32> {
    s.handle_event(NoteEvent::note_on(Note::new(note).unwrap(), 127));
    let mut out = vec![StereoFrame::SILENCE; max_frames];
    s.render(&mut out);
    out.iter().map(|f| f.l).collect()
}

/// Frecuencia por cruces ascendentes por cero con interpolación lineal.
fn measure_hz(samples: &[f32]) -> f64 {
    let mut crossings = Vec::new();
    for (i, w) in samples.windows(2).enumerate() {
        if w[0] < 0.0 && w[1] >= 0.0 {
            let frac = f64::from(-w[0] / (w[1] - w[0]));
            crossings.push(i as f64 + frac);
        }
    }
    assert!(crossings.len() > 2, "señal sin suficientes cruces");
    let first = crossings[0];
    let last = crossings[crossings.len() - 1];
    (crossings.len() - 1) as f64 * f64::from(OUT_HZ) / (last - first)
}

fn cents(measured: f64, expected: f64) -> f64 {
    1200.0 * (measured / expected).log2().abs()
}

/// Mide en un tramo estable (después del ataque, antes del final).
fn pitch_of(s: &mut Sampler, note: u8) -> f64 {
    let out = play(s, note, OUT_HZ as usize);
    measure_hz(&out[2_400..14_400])
}

#[test]
fn notes_transpose_the_sample() {
    for (note, expected) in [(60, 1_000.0), (72, 2_000.0), (48, 500.0)] {
        let mut s = sampler(sine(1_000.0, OUT_HZ, 2.0), &[]);
        let hz = pitch_of(&mut s, note);
        assert!(cents(hz, expected) < 1.0, "nota {note}: {hz} Hz");
    }
}

#[test]
fn root_note_keeps_pitch_at_other_sample_rates() {
    for rate in [44_100, 96_000] {
        let mut s = sampler(sine(1_000.0, rate, 2.0), &[]);
        let hz = pitch_of(&mut s, 60);
        assert!(cents(hz, 1_000.0) < 1.0, "sample a {rate} Hz: {hz} Hz");
    }
}

#[test]
fn root_transpose_and_fine_shift_the_pitch() {
    let mut s = sampler(
        sine(1_000.0, OUT_HZ, 2.0),
        &[
            (SamplerParamId::Transpose, 12.0),
            (SamplerParamId::Fine, 100.0),
        ],
    );
    let expected = 2_000.0 * 2f64.powf(1.0 / 12.0);
    let hz = pitch_of(&mut s, 60);
    assert!(cents(hz, expected) < 1.0, "{hz} Hz");

    let mut s = sampler(sine(1_000.0, OUT_HZ, 2.0), &[(SamplerParamId::Root, 69.0)]);
    let hz = pitch_of(&mut s, 81);
    assert!(cents(hz, 2_000.0) < 1.0, "{hz} Hz");
}

/// Último frame audible.
fn length(out: &[f32]) -> usize {
    out.iter().rposition(|x| x.abs() > 1e-4).unwrap_or(0)
}

#[test]
fn an_octave_up_lasts_half_as_long_in_one_shot() {
    let mut s = sampler(sine(1_000.0, OUT_HZ, 0.5), &[]);
    let root = length(&play(&mut s, 60, OUT_HZ as usize));
    let mut s = sampler(sine(1_000.0, OUT_HZ, 0.5), &[]);
    let octave = length(&play(&mut s, 72, OUT_HZ as usize));
    assert!(
        (root as f64 / 2.0 - octave as f64).abs() < 4.0,
        "{root} vs {octave}"
    );
    assert!(root > 23_000);
}
