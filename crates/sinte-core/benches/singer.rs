//! Benchmark de Sinte Voz (SC-2207): una voz con vibrato y todos los efectos (CHORUS, DELAY y
//! REVERB) en bloques de 128 frames a 48 kHz. El presupuesto del 10 % de un núcleo es
//! 128 / 48 000 s × 0,10 ≈ 267 µs por bloque.

use criterion::{Criterion, criterion_group, criterion_main};
use sinte_core::singer::{Singer, SingerParamId, SingerShared, lyric_link};
use sinte_core::{
    EngineMetrics, Instrument, Note, NoteEvent, ParamSource, SampleRate, StereoFrame,
};
use std::hint::black_box;
use std::sync::Arc;

const RATE_HZ: u32 = 48_000;

fn bench_singer(c: &mut Criterion) {
    let Ok(rate) = SampleRate::for_render(RATE_HZ) else {
        return;
    };
    let shared = Arc::new(SingerShared::new(Arc::new(EngineMetrics::new())));
    for (id, value) in [
        (SingerParamId::Vibrato, 50.0),
        (SingerParamId::ChorusMode, 2.0),
        (SingerParamId::DelayMix, 0.3),
        (SingerParamId::ReverbMix, 0.3),
    ] {
        let _ = shared.params.set(id, value);
    }
    let (_sender, link) = lyric_link();
    let mut singer: Singer = Singer::new(rate, Arc::clone(&shared), link);
    singer.set_params_immediate(&shared.snapshot());
    if let Some(note) = Note::new(57) {
        singer.handle_event(NoteEvent::note_on(note, 100));
    }
    let mut buf = [StereoFrame::SILENCE; 128];
    let mut group = c.benchmark_group("singer");
    group.bench_function("singer_render_128_all_effects", |b| {
        b.iter(|| Instrument::render(&mut singer, black_box(&mut buf)));
    });
    group.finish();
}

criterion_group!(benches, bench_singer);
criterion_main!(benches);
