//! Contrato del trait `Instrument` (spec 009, contracts/core-api.md): toda implementación
//! produce valores finitos en `[-1, 1]` y el resultado no depende de cómo se parte el render.
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use sinte_core::drums::{
    DrumMachine, DrumParamId, DrumShared, PatternIndex, Step, StepIndex, Track,
};
use sinte_core::{
    Engine, EngineMetrics, Instrument, Note, NoteEvent, ParamId, ParamSource, ParamStore,
    SampleRate, StereoFrame,
};
use std::sync::Arc;

const SR_HZ: u32 = 48_000;
const FRAMES: usize = 24_000;
const BLOCK_SIZES: [usize; 4] = [1, 37, 64, 512];

fn sample_rate() -> SampleRate {
    SampleRate::for_render(SR_HZ).unwrap()
}

/// Renderiza `FRAMES` frames en bloques de `block` tras enviar `events`.
fn render_in_blocks<I: Instrument>(
    mut instrument: I,
    params: &I::Params,
    events: &[NoteEvent],
    block: usize,
) -> Vec<StereoFrame> {
    instrument.set_params(params);
    for event in events {
        instrument.handle_event(*event);
    }
    let mut out = vec![StereoFrame::SILENCE; FRAMES];
    for chunk in out.chunks_mut(block) {
        instrument.render(chunk);
    }
    out
}

/// Comprueba el contrato con una fábrica de instancias idénticas.
fn check_contract<I: Instrument>(make: impl Fn() -> I, params: &I::Params, events: &[NoteEvent]) {
    let reference = render_in_blocks(make(), params, events, FRAMES);
    assert!(
        reference.iter().any(|f| f.l.abs() > 1e-4),
        "el instrumento debe sonar en la prueba"
    );
    for frame in &reference {
        for x in [frame.l, frame.r] {
            assert!(x.is_finite() && (-1.0..=1.0).contains(&x), "muestra {x}");
        }
    }
    for block in BLOCK_SIZES {
        let other = render_in_blocks(make(), params, events, block);
        assert_eq!(other, reference, "bloques de {block} frames");
    }
}

#[test]
fn engine_meets_the_instrument_contract() {
    let store = ParamStore::new();
    store.set(ParamId::Waveform, 4.0).unwrap();
    let events = [
        NoteEvent::note_on(Note::new(45).unwrap(), 110),
        NoteEvent::note_on(Note::new(57).unwrap(), 90),
    ];
    check_contract(|| Engine::new(sample_rate(), 7), &store.snapshot(), &events);
}

#[test]
fn drum_machine_meets_the_instrument_contract() {
    let shared = Arc::new(DrumShared::new(Arc::new(EngineMetrics::new())));
    shared.params.set(DrumParamId::Seq, 1.0).unwrap();
    shared.params.set(DrumParamId::Tempo, 177.0).unwrap();
    shared.params.set(DrumParamId::Swing, 0.62).unwrap();
    let p0 = PatternIndex::new(0).unwrap();
    for (i, track) in Track::ALL.into_iter().enumerate() {
        for step in [i % 16, (i * 5 + 3) % 16] {
            shared
                .bank
                .set_step(p0, track, StepIndex::new(step).unwrap(), Step::Accent);
        }
    }
    shared.request_play(true);
    let events = [NoteEvent::note_on(Note::new(38).unwrap(), 127)];
    let params = shared.snapshot();
    check_contract(
        || {
            let mut m = DrumMachine::new(sample_rate(), 7, Arc::clone(&shared));
            m.set_params_immediate(&params);
            m
        },
        &params,
        &events,
    );
}

/// Estudio de prueba: SINTE (sierra) con un clip y la entrada en vivo, DRUMS con su secuenciador
/// y un clip, metrónomo encendido y transporte en marcha (spec 010).
fn studio() -> sinte_core::studio::StudioEngine {
    use sinte_core::studio::{
        Arrangement, Clip, ClipNote, StudioEngine, StudioParamId, StudioShared, TrackIndex,
        TrackKind, compile, song_channel,
    };
    let shared = Arc::new(StudioShared::new(Arc::new(EngineMetrics::new())));
    let (sinte, drums) = (TrackIndex::new(0).unwrap(), TrackIndex::new(1).unwrap());
    shared.slot(sinte).set_kind(Some(TrackKind::Sinte));
    shared.slot(drums).set_kind(Some(TrackKind::Drums));
    shared
        .slot(sinte)
        .synth
        .set(ParamId::Waveform, 4.0)
        .unwrap();
    let kit = &shared.slot(drums).drums;
    kit.params.set(DrumParamId::Seq, 1.0).unwrap();
    let p0 = PatternIndex::new(0).unwrap();
    for step in [0, 3, 6, 10] {
        kit.bank.set_step(
            p0,
            Track::ClosedHat,
            StepIndex::new(step).unwrap(),
            Step::Accent,
        );
    }
    shared.params.set(StudioParamId::TEMPO, 133.0).unwrap();
    shared.params.set(StudioParamId::METRONOME, 1.0).unwrap();
    shared.params.set(StudioParamId::pan(sinte), -0.4).unwrap();
    shared.select(Some(sinte));
    let note = |offset, value| ClipNote {
        offset,
        length: 700,
        note: Note::new(value).unwrap(),
        velocity: 99,
    };
    let mut arrangement = Arrangement::new();
    arrangement
        .add(Clip::new(sinte, 0, 3_840, vec![note(100, 50), note(900, 53)]).unwrap())
        .unwrap();
    arrangement
        .add(Clip::new(drums, 0, 3_840, vec![note(480, 36), note(1_000, 38)]).unwrap())
        .unwrap();
    let (mut tx, rx) = song_channel();
    tx.send(compile(&arrangement)).unwrap();
    shared.request_play(true);
    let mut engine = StudioEngine::new(sample_rate(), 7, Arc::clone(&shared), rx, None);
    engine.set_params_immediate(&shared.snapshot());
    // Al soltar el emisor, la canción ya enviada sigue en la cola hasta que el motor la recoge.
    drop(tx);
    engine
}

#[test]
fn studio_engine_meets_the_instrument_contract() {
    use sinte_core::studio::{StudioParamId, StudioParams, TrackIndex};
    let mut params = StudioParams::default();
    params.set(StudioParamId::TEMPO, 133.0);
    params.set(StudioParamId::METRONOME, 1.0);
    params.set(StudioParamId::pan(TrackIndex::new(0).unwrap()), -0.4);
    let events = [NoteEvent::note_on(Note::new(62).unwrap(), 80)];
    check_contract(studio, &params, &events);
}

#[test]
fn sampler_meets_the_instrument_contract() {
    use sinte_core::sampler::{Channels, SampleBuffer, Sampler, SamplerParamId, SamplerShared};
    // Ruido blanco determinista (LCG) de 1 s.
    let mut state: u32 = 0x1234_5678;
    let noise: Vec<f32> = (0..48_000)
        .map(|_| {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            f32::from(u16::try_from(state >> 16).unwrap()) / 32_768.0 - 1.0
        })
        .collect();
    let buffer = Arc::new(SampleBuffer::new(Channels::Mono, 44_100, noise.into()).unwrap());
    let shared = Arc::new(SamplerShared::new(Arc::new(EngineMetrics::new())));
    shared.params.set(SamplerParamId::Cutoff, 3_000.0).unwrap();
    shared.params.set(SamplerParamId::DelayMix, 0.3).unwrap();
    let params = shared.snapshot();
    let events = [
        NoteEvent::note_on(Note::new(60).unwrap(), 110),
        NoteEvent::note_on(Note::new(67).unwrap(), 70),
    ];
    check_contract(
        || {
            let (mut s, _link) = Sampler::new(sample_rate(), Arc::clone(&shared));
            s.set_params_immediate(&params);
            s.set_sample_immediate(Some(Arc::clone(&buffer)), 1);
            s
        },
        &params,
        &events,
    );
}

#[test]
fn singer_meets_the_instrument_contract() {
    use sinte_core::singer::{
        Lyric, LyricSheet, Singer, SingerParamId, SingerShared, analyze, lyric_link,
    };
    let shared = Arc::new(SingerShared::new(Arc::new(EngineMetrics::new())));
    shared.params.set(SingerParamId::DelayMix, 0.3).unwrap();
    shared.params.set(SingerParamId::Breath, 0.3).unwrap();
    let params = shared.snapshot();
    let sheet = analyze(&Lyric::parse("can-ta").unwrap()).unwrap().syllables;
    let events = [
        NoteEvent::note_on(Note::new(60).unwrap(), 110),
        NoteEvent::NoteOff {
            note: Note::new(60).unwrap(),
        },
        NoteEvent::note_on(Note::new(67).unwrap(), 70),
    ];
    check_contract(
        || {
            let (mut tx, link) = lyric_link();
            tx.send(Box::new(LyricSheet::new(sheet.clone()))).unwrap();
            let mut s: Singer = Singer::new(sample_rate(), Arc::clone(&shared), link);
            s.set_params_immediate(&params);
            s
        },
        &params,
        &events,
    );
}
