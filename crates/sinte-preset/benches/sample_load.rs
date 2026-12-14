//! Benchmark de carga (SC-1404): `read_wav` de un WAV estéreo de 60 s a 48 kHz, en 16 bits
//! enteros y en 32 bits flotantes (el caso más grande admitido a esa frecuencia).

use criterion::{Criterion, criterion_group, criterion_main};
use hound::{SampleFormat, WavSpec, WavWriter};
use sinte_preset::sampler::wav::read_wav;
use std::hint::black_box;
use std::io::Cursor;

const RATE_HZ: u32 = 48_000;
const SECONDS: u32 = 60;

fn wav_bytes(bits_per_sample: u16, sample_format: SampleFormat) -> Option<Vec<u8>> {
    let spec = WavSpec {
        channels: 2,
        sample_rate: RATE_HZ,
        bits_per_sample,
        sample_format,
    };
    let mut cursor = Cursor::new(Vec::new());
    let mut writer = WavWriter::new(&mut cursor, spec).ok()?;
    // Sinusoide en flotante; triángulo en enteros (sin conversiones con pérdida).
    let mut phase = 0.0_f32;
    let mut ramp: i16 = 0;
    for _ in 0..RATE_HZ * SECONDS * 2 {
        phase = (phase + 0.029) % std::f32::consts::TAU;
        ramp = ramp.wrapping_add(331);
        let written = match sample_format {
            SampleFormat::Float => writer.write_sample(0.5 * phase.sin()),
            SampleFormat::Int => writer.write_sample(ramp / 2),
        };
        written.ok()?;
    }
    writer.finalize().ok()?;
    Some(cursor.into_inner())
}

fn bench_load(c: &mut Criterion) {
    let mut group = c.benchmark_group("sample_load");
    group.sample_size(10);
    for (label, bits, format) in [
        ("read_wav_60s_stereo_48k_i16", 16, SampleFormat::Int),
        ("read_wav_60s_stereo_48k_f32", 32, SampleFormat::Float),
    ] {
        let Some(bytes) = wav_bytes(bits, format) else {
            return;
        };
        let len = u64::try_from(bytes.len()).unwrap_or(u64::MAX);
        group.bench_function(label, |b| {
            b.iter(|| read_wav(Cursor::new(black_box(&bytes)), len, "bench.wav"));
        });
    }
    group.finish();
}

criterion_group!(benches, bench_load);
criterion_main!(benches);
