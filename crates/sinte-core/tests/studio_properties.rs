//! SC-1004: para cualquier mezcla, tipos de pista y notas válidas, la salida del estudio es finita
//! y está dentro de `[-1, 1]` (T013).
#![allow(clippy::unwrap_used)]

use proptest::prelude::*;
use sinte_core::constants::TICKS_PER_BAR;
use sinte_core::studio::{
    Arrangement, Clip, ClipNote, StudioEngine, StudioParamId, StudioShared, TrackIndex, TrackKind,
    compile, song_channel,
};
use sinte_core::{EngineMetrics, Instrument, Note, ParamSource, SampleRate, StereoFrame};
use std::sync::Arc;

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]

    #[test]
    fn output_is_finite_and_bounded(
        mix in prop::collection::vec(0.0f32..=1.0, StudioParamId::COUNT),
        kinds in prop::collection::vec(0u8..3, 8),
        notes in prop::collection::vec((0usize..8, 0u64..3_000, 1u64..800, 24u8..96, 1u8..=127), 0..40),
    ) {
        let shared = Arc::new(StudioShared::new(Arc::new(EngineMetrics::new())));
        for (id, normalized) in StudioParamId::ALL.into_iter().zip(&mix) {
            shared.params.set(id, id.spec().denormalize(*normalized)).unwrap();
        }
        for (track, kind) in TrackIndex::all().zip(&kinds) {
            let kind = match kind { 1 => Some(TrackKind::Sinte), 2 => Some(TrackKind::Drums), _ => None };
            shared.slot(track).set_kind(kind);
        }
        let mut by_track: Vec<Vec<ClipNote>> = vec![Vec::new(); 8];
        for (track, offset, length, note, velocity) in notes {
            by_track[track].push(ClipNote { offset, length, note: Note::new(note).unwrap(), velocity });
        }
        let mut arrangement = Arrangement::new();
        for (track, notes) in TrackIndex::all().zip(by_track) {
            arrangement.add(Clip::new(track, 0, TICKS_PER_BAR, notes).unwrap()).unwrap();
        }
        let (mut tx, rx) = song_channel();
        tx.send(compile(&arrangement)).unwrap();
        shared.request_play(true);
        let mut engine = StudioEngine::new(SampleRate::for_render(48_000).unwrap(), 5, Arc::clone(&shared), rx, None);
        engine.set_params_immediate(&shared.snapshot());
        let mut out = vec![StereoFrame::SILENCE; 512];
        for _ in 0..40 {
            engine.set_params(&shared.snapshot());
            engine.render(&mut out);
            for frame in &out {
                prop_assert!(frame.l.is_finite() && frame.r.is_finite());
                prop_assert!(frame.l.abs() <= 1.0 && frame.r.abs() <= 1.0);
            }
        }
    }
}
