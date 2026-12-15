//! Arranque en el navegador. Los navegadores solo dejan sonar audio después de un gesto del
//! usuario, así que el audio, el MIDI y el panel se crean dentro del clic en «Empezar»
//! (FR-1502). Hasta entonces la página muestra la portada de `web/index.html`.

use super::app::WebApp;
use super::{console, midi, storage};
use sinte_audio::{AudioOutput, StreamRequest, start_output_requested};
use sinte_core::constants::EVENT_QUEUE_CAPACITY;
use sinte_core::{Engine, EngineMetrics, EventConsumer, ParamStore, event_queue};
use sinte_gui::{GuiContext, SinteApp};
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;
use web_sys::{Document, HtmlButtonElement, HtmlCanvasElement, HtmlElement};

/// Id del `<canvas>` del panel en `web/index.html`.
const CANVAS_ID: &str = "sinte";
/// Id del botón «Empezar».
const START_BUTTON_ID: &str = "start";
/// Id de la portada que tapa el panel hasta el clic.
const COVER_ID: &str = "cover";
/// Id de la línea de estado de la portada.
const STATUS_ID: &str = "status";

/// Punto de entrada: deja el botón «Empezar» listo para arrancar todo con el clic.
pub fn main() {
    console::init();
    tracing::info!(
        event = "app_started",
        version = env!("CARGO_PKG_VERSION"),
        command = "web"
    );
    let Some(document) = web_sys::window().and_then(|w| w.document()) else {
        return;
    };
    let Some(button) = element::<HtmlButtonElement>(&document, START_BUTTON_ID) else {
        show_status(&document, "Falta el botón de inicio en la página.");
        return;
    };
    let on_click = Closure::once(move || start(&document));
    button.set_onclick(Some(on_click.as_ref().unchecked_ref()));
    on_click.forget();
    button.set_disabled(false);
    button.set_text_content(Some("Empezar"));
}

fn element<T: JsCast>(document: &Document, id: &str) -> Option<T> {
    document.get_element_by_id(id)?.dyn_into::<T>().ok()
}

fn show_status(document: &Document, text: &str) {
    if let Some(status) = document.get_element_by_id(STATUS_ID) {
        status.set_text_content(Some(text));
    }
}

/// Crea motor, audio, MIDI y panel. Se llama dentro del clic (gesto del usuario).
fn start(document: &Document) {
    let Some(canvas) = element::<HtmlCanvasElement>(document, CANVAS_ID) else {
        show_status(document, "Falta el lienzo del panel en la página.");
        return;
    };
    let metrics = Arc::new(EngineMetrics::new());
    let params = Arc::new(ParamStore::new());
    let (gui_tx, gui_rx) = event_queue(EVENT_QUEUE_CAPACITY, Arc::clone(&metrics));
    let (midi_tx, midi_rx) = event_queue(EVENT_QUEUE_CAPACITY, Arc::clone(&metrics));

    let audio = start_audio(&params, vec![gui_rx, midi_rx], &metrics);
    let midi_ports = Rc::new(RefCell::new(Vec::new()));
    midi::connect(midi_tx, Rc::clone(&midi_ports));

    let context = GuiContext {
        params,
        notes: Box::new(gui_tx),
        metrics,
        audio_device: audio.as_ref().map(|output| {
            let info = output.info();
            crate::audio_label(&info.device, info.sample_rate.hz())
        }),
        midi_port: None,
        screenshot: None,
        presets: storage::preset_library(),
    };
    hide_cover(document);
    run_panel(document.clone(), canvas, context, midi_ports, audio);
}

/// Abre Web Audio en este mismo gesto. Sin audio la app sigue («Sin audio», FR-013).
fn start_audio(
    params: &Arc<ParamStore>,
    consumers: Vec<EventConsumer>,
    metrics: &Arc<EngineMetrics>,
) -> Option<AudioOutput> {
    let nanos = web_time::SystemTime::now()
        .duration_since(web_time::UNIX_EPOCH)
        .ok()
        .map(|elapsed| elapsed.as_nanos());
    let seed = crate::seed_from_nanos(nanos);
    let started = start_output_requested(
        Arc::clone(params),
        consumers,
        Arc::clone(metrics),
        StreamRequest::WEB,
        |sample_rate| Engine::new(sample_rate, seed),
    );
    match started {
        Ok(output) => {
            let info = output.info();
            tracing::info!(
                event = "audio_stream_started",
                device = %info.device,
                sample_rate = info.sample_rate.hz(),
                channels = info.channels,
                sample_format = %info.sample_format,
                buffer_size = %info.buffer_size,
            );
            Some(output)
        }
        Err(error) => {
            tracing::error!(event = "audio_unavailable", reason = %error);
            None
        }
    }
}

fn hide_cover(document: &Document) {
    if let Some(cover) = element::<HtmlElement>(document, COVER_ID) {
        let _ = cover.style().set_property("display", "none");
    }
}

/// Arranca `eframe` en el `<canvas>` y le da el foco para el teclado de la computadora.
fn run_panel(
    document: Document,
    canvas: HtmlCanvasElement,
    context: GuiContext,
    midi_ports: midi::PortNames,
    audio: Option<AudioOutput>,
) {
    let focus = canvas.clone();
    wasm_bindgen_futures::spawn_local(async move {
        let runner = eframe::WebRunner::new();
        let started = runner
            .start(
                canvas,
                eframe::WebOptions::default(),
                Box::new(move |cc| {
                    sinte_gui::theme::apply(&cc.egui_ctx);
                    let panel = SinteApp::new(context);
                    Ok(Box::new(WebApp::new(panel, midi_ports, audio)))
                }),
            )
            .await;
        if started.is_ok() {
            let _ = focus.focus();
            return;
        }
        tracing::error!(event = "gui_unavailable", reason = "WebGL no disponible");
        show_status(&document, "Tu navegador no pudo abrir el panel (WebGL).");
        if let Some(cover) = element::<HtmlElement>(&document, COVER_ID) {
            let _ = cover.style().set_property("display", "flex");
        }
    });
}
