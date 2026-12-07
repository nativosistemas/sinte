//! SC-903: dos motores con la misma semilla, el mismo kit y el mismo patrón producen muestras
//! idénticas bit a bit, rendericen en bloques de 64 o de 512 frames (T045).
#![allow(clippy::unwrap_used)]

use sinte_core::drums::{
    DrumMachine, DrumParamId, DrumShared, PatternIndex, Step, StepIndex, Track,
};
use sinte_core::{EngineMetrics, Instrument, ParamSource, SampleRate, StereoFrame};
use std::sync::Arc;

fn render(block: usize) -> Vec<StereoFrame> {
    let shared = Arc::new(DrumShared::new(Arc::new(EngineMetrics::new())));
    shared.params.set(DrumParamId::Seq, 1.0).unwrap();
    shared.params.set(DrumParamId::Swing, 0.66).unwrap();
    let p = PatternIndex::new(0).unwrap();
    for (i, track) in Track::ALL.into_iter().enumerate() {
        for step in [i, (i + 3) % 16, (i * 7) % 16] {
            let value = if step % 2 == 0 {
                Step::Accent
            } else {
                Step::Normal
            };
            shared
                .bank
                .set_step(p, track, StepIndex::new(step).unwrap(), value);
        }
    }
    let mut machine = DrumMachine::new(
        SampleRate::for_render(44_100).unwrap(),
        42,
        Arc::clone(&shared),
    );
    machine.set_params_immediate(&shared.snapshot());
    shared.request_play(true);
    let mut out = vec![StereoFrame::SILENCE; 44_100 * 4];
    for chunk in out.chunks_mut(block) {
        machine.render(chunk);
    }
    out
}

#[test]
fn same_seed_same_kit_same_bits() {
    let a = render(64);
    let b = render(512);
    assert!(a.iter().any(|f| f.l.abs() > 0.01), "el patrón suena");
    let bits = |v: &[StereoFrame]| -> Vec<(u32, u32)> {
        v.iter().map(|f| (f.l.to_bits(), f.r.to_bits())).collect()
    };
    assert_eq!(bits(&a), bits(&b));
    assert_eq!(bits(&a), bits(&render(64)));
}
