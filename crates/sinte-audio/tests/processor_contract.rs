//! Contrato de `AudioProcessor` (integración core ↔ audio sin dispositivo).
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use sinte_audio::{AudioProcessor, PROCESS_BLOCK_FRAMES};
use sinte_core::{
    Engine, EngineMetrics, Note, NoteEvent, NoteSink, ParamId, ParamStore, SampleRate, event_queue,
};
use std::sync::Arc;

struct Rig {
    processor: AudioProcessor<ParamStore>,
    gui: sinte_core::EventProducer,
    midi: sinte_core::EventProducer,
    params: Arc<ParamStore>,
}

fn rig() -> Rig {
    let metrics = Arc::new(EngineMetrics::new());
    let (gui, gui_rx) = event_queue(16, Arc::clone(&metrics));
    let (midi, midi_rx) = event_queue(16, metrics);
    let params = Arc::new(ParamStore::new());
    let engine = Engine::new(SampleRate::for_device(48_000).unwrap(), 1);
    let processor = AudioProcessor::new(engine, Arc::clone(&params), vec![gui_rx, midi_rx]);
    Rig {
        processor,
        gui,
        midi,
        params,
    }
}

fn on(v: u8) -> NoteEvent {
    NoteEvent::note_on(Note::new(v).unwrap(), 100)
}

#[test]
fn silent_until_a_note_arrives() {
    let mut r = rig();
    let mut out = vec![1.0_f32; 512 * 2];
    r.processor.process(&mut out, 2);
    assert!(out.iter().all(|s| *s == 0.0));
}

#[test]
fn renders_notes_from_any_producer() {
    for use_midi in [false, true] {
        let mut r = rig();
        let producer = if use_midi { &mut r.midi } else { &mut r.gui };
        producer.send(on(69)).unwrap();
        let mut out = vec![0.0_f32; 1000 * 2];
        r.processor.process(&mut out, 2);
        assert!(out.iter().any(|s| s.abs() > 0.1));
        assert!(out.iter().all(|s| s.is_finite() && s.abs() <= 1.0));
    }
}

#[test]
fn reads_params_each_callback() {
    let mut r = rig();
    r.params.set(ParamId::Pan, -1.0).unwrap();
    r.gui.send(on(69)).unwrap();
    let mut out = vec![0.0_f32; 4800 * 2];
    r.processor.process(&mut out, 2);
    // Pan suavizado: al final del bloque el canal derecho es prácticamente silencio.
    let tail_right_max = out[out.len() - 200..]
        .iter()
        .skip(1)
        .step_by(2)
        .fold(0.0_f32, |m, s| m.max(s.abs()));
    assert!(tail_right_max < 0.01, "{tail_right_max}");
}

#[test]
fn handles_any_channel_count_and_partial_frames() {
    for channels in [1_usize, 2, 3, 6] {
        let mut r = rig();
        r.gui.send(on(60)).unwrap();
        // Longitud que no es múltiplo del bloque ni de los canales.
        let mut out = vec![7.0_f32; PROCESS_BLOCK_FRAMES * channels * 3 + channels + 1];
        r.processor.process(&mut out, channels);
        if channels > 1 {
            assert_eq!(*out.last().unwrap(), 0.0, "la muestra suelta se silencia");
        }
        assert!(out.iter().all(|s| s.is_finite() && s.abs() <= 1.0));
        if channels > 2 {
            for frame in out.chunks_exact(channels) {
                assert!(frame[2..].iter().all(|s| *s == 0.0));
            }
        }
    }
}

#[test]
fn zero_channels_writes_silence() {
    let mut r = rig();
    let mut out = vec![5_i16; 10];
    r.processor.process(&mut out, 0);
    assert!(out.iter().all(|s| *s == 0));
}

#[test]
fn integer_device_formats() {
    let mut r = rig();
    let mut out = vec![0_u16; 256];
    r.processor.process(&mut out, 2);
    assert!(out.iter().all(|s| *s == 32_768));
    assert!(!r.processor.engine().is_active());
}

#[test]
fn peak_tracks_the_rendered_output_and_resets() {
    let mut r = rig();
    assert_eq!(r.processor.take_peak(), sinte_core::StereoFrame::SILENCE);
    r.gui.send(on(69)).unwrap();
    let mut out = vec![0.0_f32; 2_000 * 2];
    r.processor.process(&mut out, 2);
    let loudest = out.iter().fold(0.0_f32, |m, s| m.max(s.abs()));
    let peak = r.processor.take_peak();
    assert!((peak.l.max(peak.r) - loudest).abs() < 1e-6);
    assert_eq!(r.processor.take_peak(), sinte_core::StereoFrame::SILENCE);
}
