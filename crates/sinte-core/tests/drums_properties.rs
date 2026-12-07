//! SC-902: para cualquier combinación válida de los 62 parámetros, cualquier banco y cualquier
//! velocidad, la salida es finita y está dentro de `[-1, 1]` (T046).
#![allow(clippy::unwrap_used)]

use proptest::prelude::*;
use sinte_core::drums::{DrumMachine, DrumParamId, DrumShared, PatternIndex};
use sinte_core::{
    EngineMetrics, Instrument, Note, NoteEvent, ParamSource, SampleRate, StereoFrame,
};
use std::sync::Arc;

fn normalized_values() -> impl Strategy<Value = Vec<f32>> {
    prop::collection::vec(0.0f32..=1.0, DrumParamId::COUNT)
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]

    #[test]
    fn output_is_finite_and_bounded(
        values in normalized_values(),
        rows in prop::collection::vec(any::<u32>(), 8),
        hits in prop::collection::vec((35u8..=50, 1u8..=127), 0..6),
    ) {
        let shared = Arc::new(DrumShared::new(Arc::new(EngineMetrics::new())));
        for (id, normalized) in DrumParamId::ALL.into_iter().zip(&values) {
            let spec = id.spec();
            shared.params.set(id, spec.denormalize(*normalized)).unwrap();
        }
        shared.params.set(DrumParamId::Seq, 1.0).unwrap();
        let pattern = PatternIndex::from_number(shared.params.get(DrumParamId::Pattern) + 1.0);
        let mut copy = [0u32; 8];
        copy.copy_from_slice(&rows);
        shared.bank.set_pattern(pattern, copy);
        let mut machine =
            DrumMachine::new(SampleRate::for_render(48_000).unwrap(), 9, Arc::clone(&shared));
        machine.set_params_immediate(&shared.snapshot());
        shared.request_play(true);
        let mut out = vec![StereoFrame::SILENCE; 12_000];
        for (note, velocity) in hits {
            machine.handle_event(NoteEvent::note_on(Note::new(note).unwrap(), velocity));
        }
        for chunk in out.chunks_mut(256) {
            machine.render(chunk);
        }
        for frame in out {
            prop_assert!(frame.l.is_finite() && frame.r.is_finite());
            prop_assert!(frame.l.abs() <= 1.0 && frame.r.abs() <= 1.0);
        }
    }
}
