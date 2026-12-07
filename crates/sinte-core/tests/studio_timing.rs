//! SC-1001: durante 10 minutos de canción, a varios tempos, cada nota de los clips empieza en su
//! frame calculado (error 0 frames), y el resultado no depende del troceo en bloques (T017).
#![allow(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss
)]

use sinte_core::constants::TICKS_PER_BAR;
use sinte_core::drums::sequencer::frames_until_ceil;
use sinte_core::studio::{
    Arrangement, Clip, ClipNote, StudioEngine, StudioParamId, StudioShared, TrackIndex, TrackKind,
    compile, song_channel,
};
use sinte_core::{EngineMetrics, Instrument, Note, ParamSource, SampleRate, StereoFrame};
use std::sync::Arc;

const SR_HZ: u32 = 48_000;

/// Estudio con una pista DRUMS que toca un rim shot (golpe corto) al inicio de cada compás
/// marcado, y la lista de compases.
fn studio(bpm: f32, bars: &[u64]) -> StudioEngine {
    let shared = Arc::new(StudioShared::new(Arc::new(EngineMetrics::new())));
    let track = TrackIndex::new(0).unwrap();
    shared.slot(track).set_kind(Some(TrackKind::Drums));
    shared.params.set(StudioParamId::TEMPO, bpm).unwrap();
    let mut arrangement = Arrangement::new();
    for bar in bars {
        let note = ClipNote {
            offset: 0,
            length: 10,
            note: Note::new(37).unwrap(),
            velocity: 127,
        };
        arrangement
            .add(Clip::new(track, bar * TICKS_PER_BAR, TICKS_PER_BAR, vec![note]).unwrap())
            .unwrap();
    }
    let (mut tx, rx) = song_channel();
    tx.send(compile(&arrangement)).unwrap();
    shared.request_play(true);
    let mut engine = StudioEngine::new(SampleRate::for_render(SR_HZ).unwrap(), 3, shared, rx, None);
    engine.set_metronome_enabled(false);
    let params = {
        let mut p = sinte_core::studio::StudioParams::default();
        p.set(StudioParamId::TEMPO, bpm);
        p
    };
    engine.set_params_immediate(&params);
    engine
}

/// Frames de silencio → sonido (inicio de cada golpe) en `frames`.
fn onsets(frames: &[StereoFrame], offset: usize, found: &mut Vec<usize>, was_silent: &mut bool) {
    for (i, f) in frames.iter().enumerate() {
        let silent = f.l == 0.0 && f.r == 0.0;
        if *was_silent && !silent {
            found.push(offset + i);
        }
        *was_silent = silent;
    }
}

fn run(bpm: f32, bars: &[u64], total_frames: usize, block: usize) -> Vec<usize> {
    let mut engine = studio(bpm, bars);
    let mut buffer = vec![StereoFrame::SILENCE; block];
    let (mut found, mut silent, mut done) = (Vec::new(), true, 0);
    while done < total_frames {
        let len = block.min(total_frames - done);
        engine.render(&mut buffer[..len]);
        onsets(&buffer[..len], done, &mut found, &mut silent);
        done += len;
    }
    found
}

#[test]
fn ten_minutes_without_drift_at_three_tempos() {
    for bpm in [120.0_f32, 97.0, 173.0] {
        let seconds = 600.0_f64;
        let frames_per_beat = f64::from(SR_HZ) * 60.0 / f64::from(bpm);
        let total_bars = (seconds * f64::from(SR_HZ) / (frames_per_beat * 4.0)) as u64;
        // Un golpe cada 8 compases (el rim shot dura menos de un compás a cualquier tempo).
        let bars: Vec<u64> = (0..total_bars.min(511)).step_by(8).collect();
        let total = (seconds * f64::from(SR_HZ)) as usize;
        let found = run(bpm, &bars, total, 512);
        let expected: Vec<usize> = bars
            .iter()
            .map(|bar| frames_until_ceil((bar * 4) as f64, frames_per_beat) as usize)
            .filter(|f| *f < total)
            .collect();
        assert!(expected.len() > 10, "{bpm}");
        // El primer frame del golpe puede ser 0 (la voz arranca en fase 0): se admite +1.
        assert_eq!(found.len(), expected.len(), "{bpm} BPM");
        for (got, want) in found.iter().zip(&expected) {
            assert!(
                *got == *want || *got == *want + 1,
                "{bpm} BPM: {got} vs {want}"
            );
        }
        // El desfase de la voz es el mismo en todos los golpes: error relativo 0.
        let first = found[0] - expected[0];
        assert!(
            found.iter().zip(&expected).all(|(g, w)| g - w == first),
            "{bpm} BPM"
        );
    }
}

#[test]
fn result_does_not_depend_on_the_block_size() {
    let bars = [0, 1, 3, 4];
    let reference = run(131.0, &bars, 400_000, 4_096);
    for block in [1, 63, 64, 500] {
        assert_eq!(
            run(131.0, &bars, 400_000, block),
            reference,
            "bloque {block}"
        );
    }
}

#[test]
fn params_snapshot_matches_the_store() {
    let shared = StudioShared::new(Arc::new(EngineMetrics::new()));
    shared.params.set(StudioParamId::TEMPO, 87.0).unwrap();
    assert!((shared.snapshot().tempo() - 87.0).abs() < f32::EPSILON);
}
