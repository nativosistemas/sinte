//! Integración: notas sostenidas con loop (spec 014, Historia 4; SC-1405, research R6).
#![allow(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss
)]

use sinte_core::phase::sample_increment;
use sinte_core::sampler::region::SampleRegion;
use sinte_core::sampler::voice::{Reader, SampleSlot};
use sinte_core::sampler::{
    Channels, PlayMode, SampleBuffer, Sampler, SamplerParamId, SamplerParams, SamplerShared,
};
use sinte_core::{EngineMetrics, Note, NoteEvent, ParamSource, SampleRate, StereoFrame};
use std::sync::Arc;

const OUT_HZ: u32 = 48_000;
const FRAMES: usize = 48_000;

type Id = SamplerParamId;

/// LOOP del 40 % al 60 %.
const LOOP_40_60: [(Id, f32); 3] = [(Id::Mode, 1.0), (Id::LoopStart, 0.4), (Id::LoopEnd, 0.6)];

fn mono(data: Vec<f32>) -> Arc<SampleBuffer> {
    Arc::new(SampleBuffer::new(Channels::Mono, OUT_HZ, data.into()).unwrap())
}

fn sine(frames: usize) -> Vec<f32> {
    (0..frames)
        .map(|i| (std::f32::consts::TAU * 220.0 * i as f32 / OUT_HZ as f32).sin() * 0.5)
        .collect()
}

/// Ruido filtrado (paso bajo de un polo), determinista: pasos pequeños entre muestras y
/// mucha diferencia entre puntos lejanos, para que un salto sin crossfade se note.
fn filtered_noise(frames: usize) -> Vec<f32> {
    let mut state = 0x9E37_79B9_u32;
    let mut y = 0.0_f32;
    (0..frames)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            let x = state as f32 / u32::MAX as f32 - 0.5;
            y += 0.01 * (x - y);
            y * 4.0
        })
        .collect()
}

/// Mayor salto entre muestras consecutivas (ambos canales).
fn max_step(frames: &[StereoFrame]) -> f32 {
    frames
        .windows(2)
        .map(|w| (w[1].l - w[0].l).abs().max((w[1].r - w[0].r).abs()))
        .fold(0.0, f32::max)
}

fn max_step_mono(data: &[f32]) -> f32 {
    data.windows(2)
        .map(|w| (w[1] - w[0]).abs())
        .fold(0.0, f32::max)
}

/// Marcas del loop cerca del 40 % y del 60 % donde el salto sin crossfade es máximo.
fn worst_loop(data: &[f32]) -> (f32, f32) {
    let n = data.len();
    let near = |center: usize| (center - n / 50)..(center + n / 50);
    let mut best = (0, 0, 0.0_f32);
    for i in near(n * 2 / 5) {
        for j in near(n * 3 / 5).step_by(7) {
            let jump = (data[j] - data[i]).abs();
            if jump > best.2 {
                best = (i, j, jump);
            }
        }
    }
    (best.0 as f32 / n as f32, best.1 as f32 / n as f32)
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

    fn note(&mut self, on: bool) {
        let note = Note::new(60).unwrap();
        self.sampler.handle_event(if on {
            NoteEvent::note_on(note, 127)
        } else {
            NoteEvent::NoteOff { note }
        });
    }

    fn render(&mut self, frames: usize) -> Vec<StereoFrame> {
        let mut out = vec![StereoFrame::SILENCE; frames];
        for block in out.chunks_mut(256) {
            self.sampler.render(block);
        }
        out
    }

    fn set(&mut self, id: Id, value: f32) {
        self.shared.params.set(id, value).unwrap();
        self.sampler.set_params(&self.shared.snapshot());
    }
}

fn rms(frames: &[StereoFrame]) -> f32 {
    (frames.iter().map(|f| f.l * f.l).sum::<f32>() / frames.len() as f32).sqrt()
}

#[test]
fn a_held_note_sounds_for_five_seconds_on_a_one_second_sample() {
    let mut rig = Rig::new(mono(sine(FRAMES)), &LOOP_40_60);
    rig.note(true);
    let out = rig.render(5 * FRAMES);
    for (i, block) in out.chunks(480).enumerate().skip(1) {
        assert!(rms(block) > 0.1, "silencio en el bloque {i}");
    }
}

#[test]
fn each_lap_jumps_back_to_loop_start_keeping_the_fraction() {
    // Rampa: el valor leído es la posición. Sin crossfade, la salida es la interpolación
    // lineal en la posición esperada, con LOOP START como frame siguiente a LOOP END − 1.
    let frames = 10_000_u32;
    let ramp: Vec<f32> = (0..frames).map(|i| i as f32 / frames as f32).collect();
    let buffer = SampleBuffer::new(Channels::Mono, OUT_HZ, ramp.into()).unwrap();
    let mut playback = SamplerParams::default().playback;
    playback.mode = PlayMode::Loop;
    playback.loop_start = 0.4;
    playback.loop_end = 0.6;
    playback.crossfade = 0.0;
    let region = SampleRegion::new(&playback, frames);
    assert_eq!(
        (region.loop_start, region.loop_end, region.xfade),
        (4_000, 6_000, 0)
    );
    let ratio = 1.37;
    let mut reader = Reader::new(SampleSlot::Current, region, sample_increment(ratio));
    let (loop_start, loop_end) = (4_000.0, 6_000.0);
    let mut expected = 0.0_f64;
    let mut laps = 0;
    for _ in 0..40_000 {
        if expected >= loop_end {
            expected -= loop_end - loop_start;
            laps += 1;
        }
        let index = expected.floor();
        let fraction = expected - index;
        let next = if (index + 1.0 - loop_end).abs() < 0.5 {
            loop_start
        } else {
            index + 1.0
        };
        let want = (index + (next - index) * fraction) / f64::from(frames);
        let got = reader.next(Some(&buffer), 144, &playback).unwrap().l;
        assert!(
            (f64::from(got) - want).abs() < 1e-4,
            "posición {expected}: {got} ≠ {want}"
        );
        expected += ratio;
    }
    assert!(laps >= 20, "solo {laps} vueltas");
}

#[test]
fn sc_1405_the_crossfaded_loop_never_jumps_more_than_the_sample_itself() {
    let data = filtered_noise(FRAMES);
    let own = max_step_mono(&data);
    let (loop_start, loop_end) = worst_loop(&data);
    let set = [
        (Id::Mode, 1.0),
        (Id::LoopStart, loop_start),
        (Id::LoopEnd, loop_end),
        (Id::Crossfade, 0.25),
    ];
    let mut rig = Rig::new(mono(data), &set);
    rig.note(true);
    let out = rig.render(10 * FRAMES);
    let step = max_step(&out);
    assert!(step <= own, "salto {step} > {own} del propio sample");
}

#[test]
fn after_note_off_the_loop_keeps_going_through_the_release_then_goes_idle() {
    let mut rig = Rig::new(mono(sine(FRAMES)), &LOOP_40_60);
    rig.note(true);
    // Pasada la marca del 60 %: ya está dando vueltas.
    rig.render(FRAMES);
    rig.note(false);
    let release = rig.render(2_400);
    assert!(rms(&release[..480]) > 0.1, "el release suena sobre el loop");
    rig.render(FRAMES);
    assert_eq!(rig.sampler.active_voices(), 0);
}

#[test]
fn moving_the_loop_markers_while_playing_does_not_click() {
    let data = filtered_noise(FRAMES);
    let own = max_step_mono(&data);
    let mut set = LOOP_40_60.to_vec();
    set.push((Id::Crossfade, 0.25));
    let mut rig = Rig::new(mono(data), &set);
    rig.note(true);
    let mut out = Vec::new();
    let marks = [
        (0.1, 0.3),
        (0.5, 0.9),
        (0.45, 0.5),
        (0.2, 0.95),
        (0.7, 0.72),
        (0.4, 0.6),
    ];
    for (start, end) in marks.iter().cycle().take(20) {
        rig.set(Id::LoopStart, *start);
        rig.set(Id::LoopEnd, *end);
        out.extend(rig.render(FRAMES / 2));
    }
    let step = max_step(&out);
    assert!(step <= own, "salto {step} > {own} del propio sample");
}

#[test]
fn loop_start_at_start_has_no_crossfade_and_stays_inside_the_sample() {
    let mut playback = SamplerParams::default().playback;
    playback.mode = PlayMode::Loop;
    playback.start = 0.4;
    playback.loop_start = 0.4;
    playback.loop_end = 0.6;
    playback.crossfade = 1.0;
    assert_eq!(SampleRegion::new(&playback, FRAMES as u32).xfade, 0);
    let set = [
        (Id::Mode, 1.0),
        (Id::Start, 0.4),
        (Id::LoopStart, 0.4),
        (Id::LoopEnd, 0.6),
        (Id::Crossfade, 1.0),
    ];
    let mut rig = Rig::new(mono(sine(FRAMES)), &set);
    rig.note(true);
    let out = rig.render(3 * FRAMES);
    assert!(out.iter().all(|f| f.l.is_finite() && f.l.abs() <= 1.0));
    assert!(rms(&out[2 * FRAMES..]) > 0.1, "sigue sonando en el loop");
    assert_eq!(rig.sampler.active_voices(), 1);
}
