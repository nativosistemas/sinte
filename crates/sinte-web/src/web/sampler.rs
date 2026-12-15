//! Sinte Sampler en el navegador (spec 017): el sampler con sus presets de fábrica, presets
//! propios en `localStorage` y samples que el usuario elige con LOAD o suelta sobre el panel.
//!
//! El navegador no da rutas de archivo: el WAV se lee con la API de archivos (`File`) y se
//! entrega a `SampleLoader::load_bytes`, que lo valida igual que en disco y lo guarda solo
//! durante la sesión (research R1 de la spec 017).

use super::app::Panel;
use super::{midi, start, storage};
use eframe::egui::{DroppedFileHandle, Ui};
use sinte_audio::{StreamRequest, start_output_requested};
use sinte_core::constants::EVENT_QUEUE_CAPACITY;
use sinte_core::sampler::{SampleErrorKind, Sampler, SamplerShared};
use sinte_core::{EngineMetrics, ParamSource, event_queue};
use sinte_gui::sampler::{BrowserFiles, SamplerApp, SamplerContext};
use sinte_preset::sampler::loader::{LoadOrigin, SampleLoader};
use sinte_preset::sampler::sampler_factory_presets;
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::{Document, File, HtmlInputElement};

/// Id del `<input type="file">` oculto que abre el botón LOAD.
const FILE_INPUT_ID: &str = "sample-file";
/// Tipos que ofrece el selector de archivos.
const FILE_ACCEPT: &str = ".wav,.WAV,audio/wav,audio/x-wav,audio/wave";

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
        browser_files: Some(Box::new(WebFiles {
            loader: Arc::clone(&loader),
        })),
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

/// Archivos del navegador para el panel: LOAD abre el selector y lo soltado se lee aquí.
struct WebFiles {
    loader: Arc<SampleLoader>,
}

impl BrowserFiles for WebFiles {
    fn pick(&self) {
        pick_file(Arc::clone(&self.loader));
    }

    fn dropped(&self, file: DroppedFileHandle) {
        let name = file.path().to_string_lossy().into_owned();
        let loader = Arc::clone(&self.loader);
        loader.mark_loading();
        spawn_local(async move {
            match file.bytes_async().await {
                Ok(bytes) => {
                    let _ = loader.load_bytes(&name, &bytes, LoadOrigin::Gui);
                }
                Err(_) => {
                    let _ = loader.fail_browser(&name, read_error(), LoadOrigin::Gui);
                }
            }
        });
    }
}

/// Error cuando el navegador no puede leer el archivo.
fn read_error() -> SampleErrorKind {
    SampleErrorKind::Io {
        kind: "el navegador no pudo leer el archivo".to_owned(),
    }
}

/// Abre el selector de archivos del navegador (necesita el clic en LOAD, que lo es).
fn pick_file(loader: Arc<SampleLoader>) {
    let Some(input) = file_input() else {
        tracing::warn!(event = "file_picker_unavailable");
        return;
    };
    // Vaciarlo deja volver a elegir el mismo archivo.
    input.set_value("");
    let target = input.clone();
    // Si se cancela, el cierre no se llama: el siguiente LOAD lo reemplaza.
    let on_change = Closure::once(move || {
        if let Some(file) = target.files().and_then(|list| list.get(0)) {
            read_file(file, loader);
        }
    });
    input.set_onchange(Some(on_change.as_ref().unchecked_ref()));
    on_change.forget();
    input.click();
}

/// El `<input type="file">` oculto de la página; se crea la primera vez.
fn file_input() -> Option<HtmlInputElement> {
    let document = web_sys::window()?.document()?;
    if let Some(existing) = document.get_element_by_id(FILE_INPUT_ID) {
        return existing.dyn_into::<HtmlInputElement>().ok();
    }
    let input = document
        .create_element("input")
        .ok()?
        .dyn_into::<HtmlInputElement>()
        .ok()?;
    input.set_id(FILE_INPUT_ID);
    input.set_type("file");
    input.set_accept(FILE_ACCEPT);
    input.set_hidden(true);
    // Algunos navegadores solo abren el selector de un `<input>` que está en la página.
    document.body()?.append_child(&input).ok()?;
    Some(input)
}

/// Lee `file` de forma asíncrona y lo carga; los archivos demasiado grandes ni se leen.
fn read_file(file: File, loader: Arc<SampleLoader>) {
    let name = file.name();
    if !crate::browser_file_fits(file.size()) {
        let _ = loader.fail_browser(&name, SampleErrorKind::TooLarge, LoadOrigin::Gui);
        return;
    }
    loader.mark_loading();
    spawn_local(async move {
        match JsFuture::from(file.array_buffer()).await {
            Ok(buffer) => {
                let bytes = js_sys::Uint8Array::new(&buffer).to_vec();
                let _ = loader.load_bytes(&name, &bytes, LoadOrigin::Gui);
            }
            Err(_) => {
                let _ = loader.fail_browser(&name, read_error(), LoadOrigin::Gui);
            }
        }
    });
}
