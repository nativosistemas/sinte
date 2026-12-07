//! Propiedades DSP (proptest): para cualquier combinación de parámetros y eventos,
//! la salida es finita y está en [-1, 1] (FR-008).
#![allow(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::cast_precision_loss,
    clippy::large_stack_arrays
)]

use proptest::prelude::*;
use sinte_core::{Engine, Note, NoteEvent, ParamId, ParamSource, ParamStore, SampleRate};

fn any_value() -> impl Strategy<Value = f32> {
    prop_oneof![
        8 => -200.0_f32..200.0,
        1 => Just(f32::NAN),
        1 => Just(f32::INFINITY),
        1 => Just(f32::NEG_INFINITY),
    ]
}

fn any_event() -> impl Strategy<Value = NoteEvent> {
    prop_oneof![
        (0_u8..=127, 0_u8..=127).prop_map(|(n, v)| NoteEvent::note_on(Note::new(n).unwrap(), v)),
        (0_u8..=127).prop_map(|n| NoteEvent::NoteOff {
            note: Note::new(n).unwrap()
        }),
        Just(NoteEvent::AllNotesOff),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(128))]

    #[test]
    fn output_is_always_finite_and_bounded(
        values in proptest::collection::vec(any_value(), ParamId::COUNT),
        events in proptest::collection::vec(any_event(), 1..12),
        rate_index in 0_usize..4,
        seed in any::<u64>(),
    ) {
        let rate = [44_100, 48_000, 88_200, 96_000][rate_index];
        let store = ParamStore::new();
        for (id, v) in ParamId::ALL.iter().zip(&values) {
            let _ = store.set(*id, *v);
        }
        let mut engine = Engine::new(SampleRate::for_render(rate).unwrap(), seed);
        engine.set_params(&store.snapshot());
        for event in events {
            engine.handle_event(event);
            for _ in 0..256 {
                let f = engine.next_frame();
                prop_assert!(f.l.is_finite() && f.r.is_finite());
                prop_assert!(f.l.abs() <= 1.0 && f.r.abs() <= 1.0);
            }
        }
    }

    #[test]
    fn param_store_never_holds_out_of_range_values(id_index in 0_usize..ParamId::COUNT, v in any_value()) {
        let id = ParamId::ALL[id_index];
        let store = ParamStore::new();
        let _ = store.set(id, v);
        let stored = store.get(id);
        let spec = id.spec();
        prop_assert!(stored.is_finite() && stored >= spec.min && stored <= spec.max);
    }
}
