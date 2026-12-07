//! Benchmark de rendimiento del motor (SC-002: 512 frames < 50 µs).

use criterion::{Criterion, criterion_group, criterion_main};
use sinte_core::{
    Engine, Note, NoteEvent, ParamId, ParamSource, ParamStore, SampleRate, StereoFrame,
};
use std::hint::black_box;

fn bench_render(c: &mut Criterion) {
    let Some(rate) = SampleRate::for_render(48_000).ok() else {
        return;
    };
    let Some(note) = Note::new(57) else { return };
    let mut group = c.benchmark_group("engine");
    for (name, waveform) in [("sine", 0.0), ("saw", 4.0)] {
        let store = ParamStore::new();
        let _ = store.set(ParamId::Waveform, waveform);
        let _ = store.set(ParamId::Detune, 20.0);
        let mut engine = Engine::new(rate, 1);
        engine.set_params(&store.snapshot());
        engine.handle_event(NoteEvent::note_on(note, 100));
        let mut buf = [StereoFrame::SILENCE; 512];
        group.bench_function(format!("engine_render_512_{name}"), |b| {
            b.iter(|| {
                engine.render(black_box(&mut buf));
            });
        });
    }
    bench_poly_with(
        "engine_render_512_poly8_filter",
        false,
        false,
        &mut group,
        rate,
    );
    bench_poly_with(
        "engine_render_512_poly8_filter_lfo",
        true,
        false,
        &mut group,
        rate,
    );
    bench_poly_with(
        "engine_render_512_poly8_filter_lfo_fx",
        true,
        true,
        &mut group,
        rate,
    );
    group.finish();
}

/// SC-203: 8 voces de sierra con el filtro en movimiento (envolvente en decay continuo).
fn bench_poly_with(
    name: &str,
    lfo: bool,
    fx: bool,
    group: &mut criterion::BenchmarkGroup<'_, criterion::measurement::WallTime>,
    rate: SampleRate,
) {
    let store = ParamStore::new();
    let _ = store.set(ParamId::Waveform, 4.0);
    let _ = store.set(ParamId::Cutoff, 300.0);
    let _ = store.set(ParamId::Resonance, 0.5);
    let _ = store.set(ParamId::FilterEnvAmount, 0.6);
    let _ = store.set(ParamId::FilterDecay, 5_000.0);
    let _ = store.set(ParamId::FilterSustain, 0.0);
    if fx {
        let _ = store.set(ParamId::DelayMix, 0.3);
        let _ = store.set(ParamId::ReverbMix, 0.4);
    }
    if lfo {
        let _ = store.set(ParamId::LfoPitch, 30.0);
        let _ = store.set(ParamId::LfoFilter, 0.5);
    }
    let mut engine = Engine::new(rate, 1);
    engine.set_params(&store.snapshot());
    for n in (48..64).step_by(2).filter_map(Note::new) {
        engine.handle_event(NoteEvent::note_on(n, 100));
    }
    let mut buf = [StereoFrame::SILENCE; 512];
    group.bench_function(name, |b| {
        b.iter(|| {
            engine.render(black_box(&mut buf));
        });
    });
}

criterion_group!(benches, bench_render);
criterion_main!(benches);
