//! Sinte Drums en el navegador (spec 016): la caja de ritmos con su secuenciador, los mismos
//! kits de fábrica y los kits propios en `localStorage`.

use super::{midi, start, storage};
use sinte_audio::{StreamRequest, start_output_requested};
use sinte_core::constants::EVENT_QUEUE_CAPACITY;
use sinte_core::drums::{DrumMachine, DrumParamId, DrumShared};
use sinte_core::{EngineMetrics, ParamSource, event_queue};
use sinte_gui::drums::{DrumsApp, DrumsContext};
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use web_sys::Document;

/// Punto de entrada del binario `sinte-drums-web`.
pub fn main() {
    start::boot("drums", launch);
}

/// Crea la caja, audio, MIDI y panel. Se llama dentro del clic (gesto del usuario).
fn launch(document: &Document) {
    let Some(canvas) = start::canvas(document) else {
        return;
    };
    let metrics = Arc::new(EngineMetrics::new());
    let shared = Arc::new(DrumShared::new(Arc::clone(&metrics)));
    // Como la app de escritorio: el secuenciador empieza encendido (FR-918). 1 siempre es
    // válido para un interruptor.
    let _ = shared.params.set(DrumParamId::Seq, 1.0);
    let (gui_tx, gui_rx) = event_queue(EVENT_QUEUE_CAPACITY, Arc::clone(&metrics));
    let (midi_tx, midi_rx) = event_queue(EVENT_QUEUE_CAPACITY, Arc::clone(&metrics));

    let seed = start::seed();
    let engine_shared = Arc::clone(&shared);
    let audio = start::audio_or_log(start_output_requested(
        Arc::clone(&shared),
        vec![gui_rx, midi_rx],
        metrics,
        StreamRequest::WEB,
        move |sample_rate| {
            let mut machine = DrumMachine::new(sample_rate, seed, Arc::clone(&engine_shared));
            machine.set_params_immediate(&engine_shared.snapshot());
            machine
        },
    ));
    let midi_ports = Rc::new(RefCell::new(Vec::new()));
    midi::connect(midi_tx, Rc::clone(&midi_ports));

    let context = DrumsContext {
        shared,
        notes: Box::new(gui_tx),
        audio_device: start::audio_label(audio.as_ref()),
        midi_port: None,
        screenshot: None,
        host_transport: false,
        presets: storage::library(crate::DRUMS_KIT_KEY_PREFIX),
    };
    start::run_panel(document, canvas, midi_ports, audio, move || {
        DrumsApp::new(context)
    });
}
