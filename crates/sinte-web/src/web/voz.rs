//! Sinte Voz en el navegador (spec 024): la voz cantada con sus presets de fábrica, presets
//! propios en `localStorage` y la letra en vivo, igual que `sinte-voz play` en escritorio.

use super::app::Panel;
use super::{midi, start, storage};
use eframe::egui::Ui;
use sinte_audio::{StreamRequest, start_output_requested};
use sinte_core::constants::EVENT_QUEUE_CAPACITY;
use sinte_core::singer::{LyricSender, Singer, SingerShared, lyric_link};
use sinte_core::{EngineMetrics, ParamSource, event_queue};
use sinte_gui::singer::{SingerApp, SingerContext};
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use web_sys::Document;

/// Letra con la que abre la página, para que el primer toque ya cante algo.
const INITIAL_LYRIC: &str = "can-ta y no llo-res";

/// Punto de entrada del binario `sinte-voz-web`.
pub fn main() {
    start::boot("voz", launch);
}

/// Crea la voz, audio, MIDI y panel. Se llama dentro del clic (gesto del usuario).
fn launch(document: &Document) {
    let Some(canvas) = start::canvas(document) else {
        return;
    };
    let metrics = Arc::new(EngineMetrics::new());
    let shared = Arc::new(SingerShared::new(Arc::clone(&metrics)));
    let (gui_tx, gui_rx) = event_queue(EVENT_QUEUE_CAPACITY, Arc::clone(&metrics));
    let (midi_tx, midi_rx) = event_queue(EVENT_QUEUE_CAPACITY, Arc::clone(&metrics));

    // El motor se crea al abrir el audio, dentro de esta llamada; la letra en vivo vuelve por aquí.
    let mut lyrics: Option<LyricSender> = None;
    let engine_lyrics = &mut lyrics;
    let engine_shared = Arc::clone(&shared);
    let audio = start::audio_or_log(start_output_requested(
        Arc::clone(&shared),
        vec![gui_rx, midi_rx],
        metrics,
        StreamRequest::WEB,
        move |sample_rate| {
            let (sender, link) = lyric_link();
            *engine_lyrics = Some(sender);
            let mut singer: Singer = Singer::new(sample_rate, Arc::clone(&engine_shared), link);
            singer.set_params_immediate(&engine_shared.snapshot());
            singer
        },
    ));
    let midi_ports = Rc::new(RefCell::new(Vec::new()));
    midi::connect(midi_tx, Rc::clone(&midi_ports));

    let context = SingerContext {
        shared,
        lyrics,
        notes: Box::new(gui_tx),
        audio_device: start::audio_label(audio.as_ref()),
        midi_port: None,
        screenshot: None,
        presets: storage::library(crate::SINGER_PRESET_KEY_PREFIX),
        lyric: INITIAL_LYRIC.to_owned(),
    };
    start::run_panel(document, canvas, midi_ports, audio, move || VozPanel {
        app: SingerApp::new(context),
    });
}

/// El panel de la voz.
struct VozPanel {
    app: SingerApp,
}

impl Panel for VozPanel {
    fn show(&mut self, ui: &mut Ui) {
        self.app.show(ui);
    }

    fn set_midi_port(&mut self, port: Option<String>) {
        self.app.set_midi_port(port);
    }
}
