//! Sinte Osc en el navegador (spec 015).

use super::{midi, start, storage};
use sinte_audio::{StreamRequest, start_output_requested};
use sinte_core::constants::EVENT_QUEUE_CAPACITY;
use sinte_core::{Engine, EngineMetrics, ParamStore, event_queue};
use sinte_gui::{GuiContext, SinteApp};
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use web_sys::Document;

/// Punto de entrada del binario `sinte-osc-web`.
pub fn main() {
    start::boot("osc", launch);
}

/// Crea motor, audio, MIDI y panel. Se llama dentro del clic (gesto del usuario).
fn launch(document: &Document) {
    let Some(canvas) = start::canvas(document) else {
        return;
    };
    let metrics = Arc::new(EngineMetrics::new());
    let params = Arc::new(ParamStore::new());
    let (gui_tx, gui_rx) = event_queue(EVENT_QUEUE_CAPACITY, Arc::clone(&metrics));
    let (midi_tx, midi_rx) = event_queue(EVENT_QUEUE_CAPACITY, Arc::clone(&metrics));

    let seed = start::seed();
    let audio = start::audio_or_log(start_output_requested(
        Arc::clone(&params),
        vec![gui_rx, midi_rx],
        Arc::clone(&metrics),
        StreamRequest::WEB,
        |sample_rate| Engine::new(sample_rate, seed),
    ));
    let midi_ports = Rc::new(RefCell::new(Vec::new()));
    midi::connect(midi_tx, Rc::clone(&midi_ports));

    let context = GuiContext {
        params,
        notes: Box::new(gui_tx),
        metrics,
        audio_device: start::audio_label(audio.as_ref()),
        midi_port: None,
        screenshot: None,
        presets: storage::library(crate::PRESET_KEY_PREFIX),
    };
    start::run_panel(document, canvas, midi_ports, audio, move || {
        SinteApp::new(context)
    });
}
