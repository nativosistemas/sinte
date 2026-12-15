//! Sinte Sampler en el navegador (spec 017): el sampler con sus presets de fábrica, presets
//! propios en `localStorage` y samples que el usuario elige con LOAD o suelta sobre el panel.
//!
//! El navegador no da rutas de archivo: el WAV se lee con la API de archivos (ver
//! [`super::files`]) y se entrega a `SampleLoader::load_bytes`, que lo valida igual que en disco
//! y lo guarda solo durante la sesión (research R1 de la spec 017).

use super::app::Panel;
use super::files::WebFiles;
use super::{midi, start, storage};
use eframe::egui::Ui;
use sinte_audio::{StreamRequest, start_output_requested};
use sinte_core::constants::EVENT_QUEUE_CAPACITY;
use sinte_core::sampler::{Sampler, SamplerShared};
use sinte_core::{EngineMetrics, ParamSource, event_queue};
use sinte_gui::sampler::{SamplerApp, SamplerContext};
use sinte_preset::sampler::loader::{LoadOrigin, SampleLoader};
use sinte_preset::sampler::sampler_factory_presets;
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use web_sys::Document;

/// Punto de entrada del binario `sinte-sampler-web`.
pub fn main() {
    start::boot("sampler", launch);
}

/// Crea el sampler, audio, MIDI y panel. Se llama dentro del clic (gesto del usuario).
fn launch(document: &Document) {
    let Some(canvas) = start::canvas(document) else {
        return;
    };
    let metrics = Arc::new(EngineMetrics::new());
    let shared = Arc::new(SamplerShared::new(Arc::clone(&metrics)));
    // En el navegador no hay hilos: el cargador carga en el hilo que llama.
    let loader = Arc::new(SampleLoader::detached());
    if let Some(init) = sampler_factory_presets().first() {
        // Como en escritorio: el sonido inicial es «Init», con su sample de fábrica.
        let _ = loader.apply_preset_now(init, &shared.params, LoadOrigin::Preset);
    }
    let (gui_tx, gui_rx) = event_queue(EVENT_QUEUE_CAPACITY, Arc::clone(&metrics));
    let (midi_tx, midi_rx) = event_queue(EVENT_QUEUE_CAPACITY, Arc::clone(&metrics));

    let engine_shared = Arc::clone(&shared);
    let engine_loader = Arc::clone(&loader);
    let audio = start::audio_or_log(start_output_requested(
        Arc::clone(&shared),
        vec![gui_rx, midi_rx],
        metrics,
        StreamRequest::WEB,
        move |sample_rate| {
            let (mut sampler, link) = Sampler::new(sample_rate, Arc::clone(&engine_shared));
            sampler.set_params_immediate(&engine_shared.snapshot());
            engine_loader.attach(link);
            sampler
        },
    ));
    let midi_ports = Rc::new(RefCell::new(Vec::new()));
    midi::connect(midi_tx, Rc::clone(&midi_ports));

    let context = SamplerContext {
        shared,
        loader: Arc::clone(&loader),
        notes: Box::new(gui_tx),
        audio_device: start::audio_label(audio.as_ref()),
        midi_port: None,
        screenshot: None,
        presets: storage::library(crate::SAMPLER_PRESET_KEY_PREFIX),
        accept_drops: true,
        browser_files: Some(Box::new(WebFiles::new(Arc::clone(&loader)))),
    };
    start::run_panel(document, canvas, midi_ports, audio, move || SamplerPanel {
        app: SamplerApp::new(context),
        loader,
    });
}

/// El panel del sampler más el mantenimiento que en escritorio hace el hilo del cargador.
struct SamplerPanel {
    app: SamplerApp,
    loader: Arc<SampleLoader>,
}

impl Panel for SamplerPanel {
    fn show(&mut self, ui: &mut Ui) {
        // Sin hilo `sample-loader`: cada frame se liberan los samples retirados por el motor
        // y se reintenta el cambio de sample pendiente.
        self.loader.service();
        self.app.show(ui);
    }

    fn set_midi_port(&mut self, port: Option<String>) {
        self.app.set_midi_port(port);
    }
}
