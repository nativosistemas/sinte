//! Propiedades del sampler (spec 014, SC-1406): con cualquier combinación válida de los 32
//! parámetros, notas, velocidades y sample (incluido uno a 0 dBFS con DC), la salida es finita
//! y está en `[-1, 1]`.
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use proptest::prelude::*;
use sinte_core::sampler::{Channels, SampleBuffer, Sampler, SamplerParamId, SamplerShared};
use sinte_core::{EngineMetrics, Note, NoteEvent, ParamSource, SampleRate, StereoFrame};
use std::sync::Arc;

const OUT_HZ: u32 = 48_000;

/// Sample de prueba: ruido, DC a 0 dBFS o ruido estéreo, a 22,05–96 kHz.
fn sample() -> impl Strategy<Value = SampleBuffer> {
    let rate = prop_oneof![Just(22_050_u32), Just(44_100), Just(48_000), Just(96_000)];
    prop_oneof![
        (
            rate.clone(),
            proptest::collection::vec(-1.0_f32..=1.0, 1..2_000)
        )
            .prop_map(|(r, d)| SampleBuffer::new(Channels::Mono, r, d.into()).unwrap()),
        (rate.clone(), 1_usize..2_000).prop_map(|(r, n)| {
            SampleBuffer::new(Channels::Mono, r, vec![1.0; n].into()).unwrap()
        }),
        (rate, proptest::collection::vec(-1.0_f32..=1.0, 1..1_000)).prop_map(|(r, mut d)| {
            if d.len() % 2 == 1 {
                d.push(1.0);
            }
            SampleBuffer::new(Channels::Stereo, r, d.into()).unwrap()
        }),
    ]
}

/// Posición normalizada del control (con la curva de cada parámetro), con los extremos más
/// probables: ahí están los casos peligrosos (resonancia máxima, volumen al máximo…).
fn position() -> impl Strategy<Value = f32> {
    prop_oneof![3 => 0.0_f32..=1.0, 1 => Just(0.0), 1 => Just(1.0)]
}

/// Evento: nota, velocidad (0 = Note Off) y frames que se renderizan después.
fn events() -> impl Strategy<Value = Vec<(u8, u8, usize)>> {
    proptest::collection::vec((0_u8..=127, 0_u8..=127, 0_usize..2_000), 1..16)
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    #[test]
    fn output_is_always_finite_and_bounded(
        positions in proptest::collection::vec(position(), SamplerParamId::COUNT),
        buffer in sample(),
        events in events(),
    ) {
        let shared = Arc::new(SamplerShared::new(Arc::new(EngineMetrics::new())));
        for (id, t) in SamplerParamId::ALL.iter().zip(&positions) {
            let spec = id.spec();
            shared.params.set(*id, spec.denormalize(*t)).unwrap();
        }
        let (mut s, _link) =
            Sampler::new(SampleRate::for_render(OUT_HZ).unwrap(), shared.clone());
        s.set_params_immediate(&shared.snapshot());
        s.set_sample_immediate(Some(Arc::new(buffer)), 1);
        let mut out = vec![StereoFrame::SILENCE; 2_000];
        for (note, velocity, frames) in events {
            let note = Note::new(note).unwrap();
            s.handle_event(NoteEvent::note_on(note, velocity));
            s.render(&mut out[..frames]);
            for f in &out[..frames] {
                prop_assert!(f.l.is_finite() && f.r.is_finite());
                prop_assert!(f.l.abs() <= 1.0 && f.r.abs() <= 1.0, "{f:?}");
            }
        }
    }
}
