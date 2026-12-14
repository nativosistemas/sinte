//! Benchmark del sampler (SC-1408): 8 voces en bucle sobre el sample más largo admitido
//! (60 s estéreo a 48 kHz) en bloques de 512 frames, frente al motor de Sinte con 8 voces.
//! El tiempo de carga de un WAV de 60 s (SC-1404) se mide en `sinte-preset/benches/sample_load.rs`.

use criterion::{Criterion, criterion_group, criterion_main};
use sinte_core::constants::MAX_SAMPLE_SECONDS;
use sinte_core::sampler::{Channels, SampleBuffer, Sampler, SamplerParamId, SamplerShared};
use sinte_core::{
    Engine, EngineMetrics, Instrument, Note, NoteEvent, ParamId, ParamSource, ParamStore,
    SampleRate, StereoFrame,
};
use std::hint::black_box;
use std::sync::Arc;

const RATE_HZ: u32 = 48_000;

/// 60 s estéreo de un tono con fase en `f32` (sin conversiones de enteros).
fn longest_sample() -> Option<Arc<SampleBuffer>> {
    let samples = usize::try_from(MAX_SAMPLE_SECONDS * RATE_HZ).ok()? * 2;
    let mut phase = 0.0_f32;
    let data: Box<[f32]> = (0..samples)
        .map(|_| {
            phase = (phase + 0.029) % std::f32::consts::TAU;
            0.5 * phase.sin()
        })
        .collect();
    SampleBuffer::new(Channels::Stereo, RATE_HZ, data)
        .ok()
        .map(Arc::new)
}

fn bench_sampler(c: &mut Criterion) {
    let Some(rate) = SampleRate::for_render(RATE_HZ).ok() else {
        return;
    };
    let Some(sample) = longest_sample() else {
        return;
    };
    let mut group = c.benchmark_group("sampler");
    let mut buf = [StereoFrame::SILENCE; 512];

    // Sampler: 8 voces en LOOP (no se agotan durante la medida), con transposición distinta.
    let shared = Arc::new(SamplerShared::new(Arc::new(EngineMetrics::new())));
    let _ = shared.params.set(SamplerParamId::Mode, 1.0);
    let (mut sampler, _link) = Sampler::new(rate, Arc::clone(&shared));
    sampler.set_params_immediate(&shared.snapshot());
    sampler.set_sample_immediate(Some(sample), 1);
    for n in 0..8u8 {
        if let Some(note) = Note::new(48 + n * 3) {
            sampler.handle_event(NoteEvent::note_on(note, 100));
        }
    }
    group.bench_function("sampler_render_512_poly8_60s", |b| {
        b.iter(|| Instrument::render(&mut sampler, black_box(&mut buf)));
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

criterion_group!(benches, bench_sampler);
criterion_main!(benches);
