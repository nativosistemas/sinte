//! Principio I: `DrumMachine` no reserva ni libera memoria después de construirse (T077).
//!
//! Binario propio: `allocation-counter` sustituye el asignador global. Cuenta solo las reservas
//! del hilo que mide, así que los tests en paralelo no se afectan.
#![allow(clippy::unwrap_used)]

use allocation_counter::{AllocationInfo, measure};
use sinte_core::drums::{
    DrumMachine, DrumParamId, DrumShared, HostTransport, PatternIndex, Step, StepIndex, Track,
};
use sinte_core::{
    EngineMetrics, Instrument, Note, NoteEvent, ParamSource, SampleRate, StereoFrame,
};
use std::sync::Arc;

const SAMPLE_RATE: u32 = 48_000;
const BLOCK: usize = 512;
/// Más de dos compases a 300 BPM.
const BLOCKS: usize = 200;

/// Caja con las 8 pistas acentuadas en los 16 pasos de los patrones 1 y 2, a 300 BPM.
fn busy_machine() -> (Arc<DrumShared>, DrumMachine) {
    let shared = Arc::new(DrumShared::new(Arc::new(EngineMetrics::new())));
    shared.params.set(DrumParamId::Seq, 1.0).unwrap();
    shared.params.set(DrumParamId::Tempo, 300.0).unwrap();
    shared.params.set(DrumParamId::Swing, 0.66).unwrap();
    for pattern in [0, 1].map(|p| PatternIndex::new(p).unwrap()) {
        for track in Track::ALL {
            for step in StepIndex::all() {
                shared.bank.set_step(pattern, track, step, Step::Accent);
            }
        }
    }
    let rate = SampleRate::for_render(SAMPLE_RATE).unwrap();
    let mut machine = DrumMachine::new(rate, 1, Arc::clone(&shared));
    machine.set_params_immediate(&shared.snapshot());
    (shared, machine)
}

/// Renderiza `BLOCKS` bloques y devuelve el pico y si se llegó a sonar el patrón 2.
fn render(machine: &mut DrumMachine, mut each: impl FnMut(&mut DrumMachine, usize)) -> (f32, bool) {
    let mut buf = [StereoFrame::SILENCE; BLOCK];
    let (mut peak, mut second) = (0.0_f32, false);
    for block in 0..BLOCKS {
        each(machine, block);
        machine.render(&mut buf);
        peak = buf.iter().fold(peak, |p, f| p.max(f.l.abs()));
        second |= machine.pattern() == PatternIndex::new(1).unwrap();
    }
    (peak, second)
}

#[test]
fn the_counter_sees_allocations_and_frees() {
    let info = measure(|| drop(std::hint::black_box(vec![0_u8; 16])));
    assert_eq!(info.count_total, 1);
    let held = vec![0_u8; 16];
    let info = measure(|| drop(std::hint::black_box(held)));
    assert_eq!(info.count_current, -1, "también ve una liberación suelta");
}

#[test]
fn own_clock_with_params_play_and_pattern_changes_never_allocates() {
    let (shared, mut machine) = busy_machine();
    let mut result = (0.0, false);
    let info = measure(|| {
        shared.request_play(true);
        result = render(&mut machine, |machine, block| {
            if block == 20 {
                let _ = shared.params.set(DrumParamId::Pattern, 1.0);
            }
            if block == 150 {
                shared.request_play(false);
            }
            let pan = if block % 2 == 0 { -0.5 } else { 0.5 };
            let _ = shared.params.set(DrumParamId::pan(Track::Kick), pan);
            machine.set_params(&shared.snapshot());
        });
    });
    assert!(result.0 > 0.01, "el patrón suena");
    assert!(result.1, "cambió al patrón 2");
    assert_eq!(info, AllocationInfo::default());
}

#[test]
fn host_transport_never_allocates() {
    let (_shared, mut machine) = busy_machine();
    let mut result = (0.0, false);
    let info = measure(|| {
        let mut position = 0.0;
        result = render(&mut machine, |machine, block| {
            // Un salto de posición y, al final, un anfitrión que deja de informar.
            if block == 100 {
                position = 32.5;
            }
            machine.set_host_transport((block < 180).then_some(HostTransport {
                tempo_bpm: 300.0,
                position_beats: position,
                bar_start_beats: (position / 4.0_f64).floor() * 4.0,
                playing: true,
            }));
            position += 512.0 / 48_000.0 * 300.0 / 60.0;
        });
    });
    assert!(result.0 > 0.01, "el patrón suena");
    assert_eq!(info, AllocationInfo::default());
}

#[test]
fn every_midi_note_never_allocates() {
    let (_shared, mut machine) = busy_machine();
    let mut result = (0.0, false);
    let info = measure(|| {
        result = render(&mut machine, |machine, block| {
            // Las 128 notas: las 8 pistas GM, los cambios de patrón y las que se ignoran.
            if let Some(note) = u8::try_from(block).ok().and_then(Note::new) {
                machine.handle_event(NoteEvent::note_on(note, 127));
            }
            if block == 190 {
                machine.handle_event(NoteEvent::AllNotesOff);
            }
        });
    });
    assert!(result.0 > 0.01, "las notas suenan");
    assert_eq!(info, AllocationInfo::default());
}
