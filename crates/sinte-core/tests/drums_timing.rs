//! SC-901: en 10 minutos a 120 BPM y 48 kHz, cada golpe empieza en su frame calculado
//! (error 0 frames), con y sin swing (T017, T040).
#![allow(
    clippy::unwrap_used,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss
)]

use sinte_core::drums::sequencer::{frames_until, swing_offset_steps};
use sinte_core::drums::{
    DrumMachine, DrumParamId, DrumShared, PatternIndex, Step, StepIndex, Track,
};
use sinte_core::{EngineMetrics, Instrument, ParamSource, SampleRate, StereoFrame};
use std::sync::Arc;

const SR_HZ: u32 = 48_000;
const MINUTES: u64 = 10;
const FRAMES_PER_STEP: f64 = 6_000.0;

/// Frames de inicio de los golpes: primer frame no nulo tras silencio, menos 1 (el KICK
/// empieza en fase 0, así que su primera muestra es exactamente 0).
fn onsets(machine: &mut DrumMachine, total: u64) -> Vec<u64> {
    let mut found = Vec::new();
    let mut block = vec![StereoFrame::SILENCE; 4_096];
    let mut frame = 0u64;
    let mut silent_run = u64::MAX;
    while frame < total {
        machine.render(&mut block);
        for f in &block {
            if f.l == 0.0 && f.r == 0.0 {
                silent_run = silent_run.saturating_add(1);
            } else {
                if silent_run > 1_000 && frame - 1 < total {
                    found.push(frame - 1);
                }
                silent_run = 0;
            }
            frame += 1;
        }
    }
    found
}

fn check(swing: f32, step: usize) {
    let shared = Arc::new(DrumShared::new(Arc::new(EngineMetrics::new())));
    shared.params.set(DrumParamId::Seq, 1.0).unwrap();
    shared.params.set(DrumParamId::Swing, swing).unwrap();
    shared.params.set(DrumParamId::KickDecay, 100.0).unwrap();
    let p0 = PatternIndex::new(0).unwrap();
    shared
        .bank
        .set_step(p0, Track::Kick, StepIndex::new(step).unwrap(), Step::Normal);
    let mut machine = DrumMachine::new(
        SampleRate::for_render(SR_HZ).unwrap(),
        1,
        Arc::clone(&shared),
    );
    machine.set_params_immediate(&shared.snapshot());
    shared.request_play(true);
    let total = MINUTES * 60 * u64::from(SR_HZ);
    let found = onsets(&mut machine, total);
    let bars = total / (16 * 6_000);
    assert_eq!(found.len() as u64, bars, "un golpe por compás");
    for (bar, onset) in found.into_iter().enumerate() {
        let abs_step = bar as u64 * 16 + step as u64;
        let expected = frames_until(
            abs_step as f64 + swing_offset_steps(abs_step, swing),
            FRAMES_PER_STEP,
        );
        assert_eq!(onset, expected, "compás {bar}, swing {swing}");
    }
}

#[test]
fn ten_minutes_without_swing() {
    check(0.5, 0);
}

#[test]
fn ten_minutes_with_swing_66_on_an_offbeat() {
    check(0.66, 1);
}

#[test]
fn ten_minutes_with_swing_75_on_an_offbeat() {
    check(0.75, 5);
}
