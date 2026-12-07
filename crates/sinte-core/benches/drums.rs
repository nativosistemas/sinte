//! Benchmark de la caja de ritmos (SC-904): 8 pistas disparando a la vez en bloques de 512
//! frames, frente al motor de Sinte con 8 voces (`benches/engine.rs`).

use criterion::{Criterion, criterion_group, criterion_main};
use sinte_core::drums::{
    DrumMachine, DrumParamId, DrumShared, PatternIndex, Step, StepIndex, Track,
};
use sinte_core::{
    Engine, EngineMetrics, Instrument, Note, NoteEvent, ParamId, ParamSource, ParamStore,
    SampleRate, StereoFrame,
};
use std::hint::black_box;
use std::sync::Arc;

fn bench_drums(c: &mut Criterion) {
    let Some(rate) = SampleRate::for_render(48_000).ok() else {
        return;
    };
    let mut group = c.benchmark_group("drums");

    // Caja: las 8 pistas en las 16 semicorcheas a 300 BPM y decaimientos largos.
    let shared = Arc::new(DrumShared::new(Arc::new(EngineMetrics::new())));
    let _ = shared.params.set(DrumParamId::Seq, 1.0);
    let _ = shared.params.set(DrumParamId::Tempo, 300.0);
    for track in Track::ALL {
        for id in DrumParamId::sound(track) {
            if id.spec().name == "DECAY" {
                let _ = shared.params.set(*id, id.spec().max);
            }
        }
        for step in StepIndex::all() {
            if let Some(pattern) = PatternIndex::new(0) {
                shared.bank.set_step(pattern, track, step, Step::Accent);
            }
        }
    }
    let mut machine = DrumMachine::new(rate, 1, Arc::clone(&shared));
    machine.set_params_immediate(&shared.snapshot());
    shared.request_play(true);
    let mut buf = [StereoFrame::SILENCE; 512];
    group.bench_function("drums_render_512_8_tracks", |b| {
        b.iter(|| machine.render(black_box(&mut buf)));
    });

    // Referencia: Sinte con 8 voces (sierra, filtro).
    let store = ParamStore::new();
    let _ = store.set(ParamId::Waveform, 4.0);
    let mut engine = Engine::new(rate, 1);
    engine.set_params(&store.snapshot());
    for n in 0..8u8 {
        if let Some(note) = Note::new(48 + n * 3) {
            engine.handle_event(NoteEvent::note_on(note, 100));
        }
    }
    group.bench_function("sinte_render_512_poly8", |b| {
        b.iter(|| Instrument::render(&mut engine, black_box(&mut buf)));
    });
    group.finish();
}

criterion_group!(benches, bench_drums);
criterion_main!(benches);
