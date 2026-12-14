//! Integración: dar forma al sonido del sampler (spec 014, Historia 3; FR-1423, FR-1430).
#![allow(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss
)]

use sinte_core::constants::{MAX_CUTOFF_HZ, MIN_CUTOFF_HZ};
use sinte_core::effects::Effects;
use sinte_core::filter::StereoFilter;
use sinte_core::params::OscillatorParams;
use sinte_core::sampler::{
    Channels, SampleBuffer, Sampler, SamplerParamId, SamplerParams, SamplerShared,
};
use sinte_core::{EngineMetrics, Note, NoteEvent, ParamId, ParamSource, SampleRate, StereoFrame};
use std::sync::Arc;

const OUT_HZ: u32 = 48_000;
const FRAMES: usize = 48_000;

type Id = SamplerParamId;

fn mono(data: Vec<f32>) -> Arc<SampleBuffer> {
    Arc::new(SampleBuffer::new(Channels::Mono, OUT_HZ, data.into()).unwrap())
}

/// Ruido blanco determinista en `[-0.5, 0.5)`.
fn noise(frames: usize) -> Vec<f32> {
    let mut state = 0x2545_F491_u32;
    (0..frames)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            (state as f32 / u32::MAX as f32) - 0.5
        })
        .collect()
}

fn sine(freq_hz: f32, frames: usize) -> Vec<f32> {
    (0..frames)
        .map(|i| (std::f32::consts::TAU * freq_hz * i as f32 / OUT_HZ as f32).sin() * 0.5)
        .collect()
}

struct Rig {
    sampler: Sampler,
    shared: Arc<SamplerShared>,
}

impl Rig {
    fn new(buffer: Arc<SampleBuffer>, set: &[(Id, f32)]) -> Self {
        let shared = Arc::new(SamplerShared::new(Arc::new(EngineMetrics::new())));
        for (id, value) in set {
            shared.params.set(*id, *value).unwrap();
        }
        let (mut sampler, _link) =
            Sampler::new(SampleRate::for_render(OUT_HZ).unwrap(), shared.clone());
        sampler.set_params_immediate(&shared.snapshot());
        sampler.set_sample_immediate(Some(buffer), 1);
        Self { sampler, shared }
    }

    fn note_on(&mut self) {
        self.sampler
            .handle_event(NoteEvent::note_on(Note::new(60).unwrap(), 127));
    }

    fn render(&mut self, frames: usize) -> Vec<StereoFrame> {
        let mut out = vec![StereoFrame::SILENCE; frames];
        self.sampler.render(&mut out);
        out
    }

    /// Cambia un parámetro como lo haría la GUI (con suavizado).
    fn set(&mut self, id: Id, value: f32) {
        self.shared.params.set(id, value).unwrap();
        self.sampler.set_params(&self.shared.snapshot());
    }

    /// Frames de salida hasta que la voz calla (frame a frame).
    fn frames_until_silent(&mut self, max: usize) -> usize {
        for n in 0..max {
            if self.sampler.active_voices() == 0 {
                return n;
            }
            self.render(1);
        }
        max
    }
}

#[test]
fn start_at_25_percent_begins_at_that_frame() {
    // Antes del 25 % el sample es positivo; desde ahí, negativo.
    let k = FRAMES / 4;
    let data = (0..FRAMES)
        .map(|i| if i < k { 0.5 } else { -0.5 })
        .collect();
    let mut rig = Rig::new(mono(data), &[(Id::Start, 0.25)]);
    rig.note_on();
    let out = rig.render(2_400);
    assert!(
        out.iter().all(|f| f.l <= 1e-6),
        "suena algo de antes del START"
    );
    // Con la nota en la altura original, la voz lee exactamente `frames − k` frames.
    let mut rig = Rig::new(mono(vec![0.5; FRAMES]), &[(Id::Start, 0.25)]);
    rig.note_on();
    assert_eq!(rig.frames_until_silent(FRAMES), FRAMES - k);
}

#[test]
fn end_at_50_percent_stops_there_with_a_fade_while_held() {
    let mut rig = Rig::new(mono(vec![0.5; FRAMES]), &[(Id::End, 0.5)]);
    rig.note_on();
    let out = rig.render(FRAMES / 2);
    assert_eq!(
        rig.sampler.active_voices(),
        0,
        "la nota sigue pulsada y calla en END"
    );
    let steady = out[FRAMES / 4].l.abs();
    let last = out[FRAMES / 2 - 1].l.abs();
    assert!(steady > 0.1);
    assert!(
        last < steady * 0.05,
        "sin fundido: {last} frente a {steady}"
    );
}

/// Energía de la banda por encima de `from_hz` en una ventana de 4096 frames (DFT directa).
fn band_energy(samples: &[f32], from_hz: f64) -> f64 {
    let n = 4_096;
    let window = &samples[..n];
    let first_bin = (from_hz * n as f64 / f64::from(OUT_HZ)).ceil() as usize;
    let mut total = 0.0;
    for bin in first_bin..n / 2 {
        let w = std::f64::consts::TAU * bin as f64 / n as f64;
        let (step_sin, step_cos) = w.sin_cos();
        let (mut s, mut c) = (0.0_f64, 1.0_f64);
        let (mut re, mut im) = (0.0, 0.0);
        for x in window {
            re += f64::from(*x) * c;
            im -= f64::from(*x) * s;
            (s, c) = (s * step_cos + c * step_sin, c * step_cos - s * step_sin);
        }
        total += re * re + im * im;
    }
    total
}

#[test]
fn a_500_hz_low_pass_removes_at_least_20_db_above_2_khz() {
    let energy = |cutoff: f32| {
        let mut rig = Rig::new(
            mono(noise(FRAMES)),
            &[(Id::Cutoff, cutoff), (Id::FilterType, 0.0)],
        );
        rig.note_on();
        let out: Vec<f32> = rig.render(12_000).iter().map(|f| f.l).collect();
        band_energy(&out[4_800..], 2_000.0)
    };
    let open = energy(MAX_CUTOFF_HZ);
    let closed = energy(500.0);
    let drop_db = 10.0 * (open / closed).log10();
    assert!(drop_db >= 20.0, "solo cae {drop_db:.1} dB");
}

#[test]
fn filter_and_effects_match_sinte_for_the_same_values() {
    let mut sampler_values = sinte_core::sampler::params::default_values();
    let mut sinte_values = ParamId::ALL.map(|id| id.spec().default);
    let mut seed = 7_u32;
    for id in SamplerParamId::ALL {
        let Some(sinte) = id.sinte() else { continue };
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let spec = sinte.spec();
        let t = seed as f32 / u32::MAX as f32;
        let value = spec.min + (spec.max - spec.min) * t;
        sampler_values[id.index()] = value;
        sinte_values[sinte.index()] = value;
    }
    let ours = SamplerParams::from_values(&sampler_values);
    let theirs = OscillatorParams::from_values(&sinte_values);
    assert_eq!(ours.filter, theirs.filter);
    assert_eq!(ours.effects, theirs.effects);
    // Misma entrada ⇒ misma salida.
    let sr = SampleRate::for_render(OUT_HZ).unwrap();
    let (mut fa, mut fb) = (
        StereoFilter::new(&ours.filter, sr),
        StereoFilter::new(&theirs.filter, sr),
    );
    let (mut ea, mut eb) = (
        Effects::new(&ours.effects, sr),
        Effects::new(&theirs.effects, sr),
    );
    for (i, x) in noise(4_800).into_iter().enumerate() {
        let env = (i % 100) as f32 / 100.0;
        let a = fa.process(x, -x, env, 64.0, 0.0);
        let b = fb.process(x, -x, env, 64.0, 0.0);
        assert_eq!(a, b);
        assert_eq!(ea.process(a.0, a.1), eb.process(b.0, b.1));
    }
}

/// Mayor salto entre muestras consecutivas (ambos canales).
fn max_step(frames: &[StereoFrame]) -> f32 {
    frames
        .windows(2)
        .map(|w| (w[1].l - w[0].l).abs().max((w[1].r - w[0].r).abs()))
        .fold(0.0, f32::max)
}

/// Salto máximo con el parámetro quieto en `value`.
fn quiet_step(id: Id, value: f32) -> f32 {
    let mut rig = Rig::new(mono(sine(440.0, FRAMES)), &[(id, value)]);
    rig.note_on();
    rig.render(4_800);
    max_step(&rig.render(4_800))
}

/// Salto máximo al llevar el parámetro de `from` a `to` de un frame al siguiente.
fn sweep_step(id: Id, from: f32, to: f32) -> f32 {
    let mut rig = Rig::new(mono(sine(440.0, FRAMES)), &[(id, from)]);
    rig.note_on();
    let before = rig.render(4_800);
    rig.set(id, to);
    let mut after = vec![*before.last().unwrap()];
    after.extend(rig.render(4_800));
    max_step(&after)
}

#[test]
fn moving_cutoff_volume_and_pan_end_to_end_does_not_click() {
    let cases = [
        (Id::Cutoff, MIN_CUTOFF_HZ, MAX_CUTOFF_HZ),
        (Id::Volume, 0.0, 1.0),
        (Id::Pan, -1.0, 1.0),
    ];
    for (id, low, high) in cases {
        // Un clic es una discontinuidad: un salto bastante mayor que el paso normal de la
        // señal. El margen de 0,01 (−40 dBFS) es el mismo del test de declic de la voz; absorbe
        // el leve sobreimpulso del filtro de Sinte al abrirse.
        let reference = quiet_step(id, low).max(quiet_step(id, high));
        for (from, to) in [(low, high), (high, low)] {
            let step = sweep_step(id, from, to);
            assert!(
                step <= reference + 0.01,
                "{id:?} {from} → {to}: salto {step} frente a {reference} quieto"
            );
        }
    }
}
