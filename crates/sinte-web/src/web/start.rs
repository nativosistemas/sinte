//! Arranque en el navegador, común a todos los programas. Los navegadores solo dejan sonar
//! audio después de un gesto del usuario, así que el audio, el MIDI y el panel se crean dentro
//! del clic en «Empezar» (FR-1502). Hasta entonces la página muestra su portada.

use super::app::{Panel, WebApp};
use super::{console, midi};
use sinte_audio::{AudioError, AudioOutput};
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;
use web_sys::{Document, HtmlButtonElement, HtmlCanvasElement, HtmlElement};

/// Id del `<canvas>` del panel en la página.
const CANVAS_ID: &str = "sinte";
/// Id del botón «Empezar».
const START_BUTTON_ID: &str = "start";
/// Id de la portada que tapa el panel hasta el clic.
const COVER_ID: &str = "cover";
/// Id de la línea de estado de la portada.
const STATUS_ID: &str = "status";

/// Punto de entrada de un programa: deja el botón «Empezar» listo para llamar a `launch`
/// con el clic. `program` es el nombre corto del programa en los logs (`osc`, `drums`…).
pub fn boot(program: &'static str, launch: fn(&Document)) {
    console::init();
    tracing::info!(
        event = "app_started",
        version = env!("CARGO_PKG_VERSION"),
        command = "web",
        program,
    );
    let Some(document) = web_sys::window().and_then(|w| w.document()) else {
        return;
    };
    let Some(button) = element::<HtmlButtonElement>(&document, START_BUTTON_ID) else {
        show_status(&document, "Falta el botón de inicio en la página.");
        return;
    };
    let on_click = Closure::once(move || launch(&document));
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

/// Lienzo del panel, o `None` (con el aviso en la portada) si la página no lo tiene.
pub fn canvas(document: &Document) -> Option<HtmlCanvasElement> {
    let canvas = element::<HtmlCanvasElement>(document, CANVAS_ID);
    if canvas.is_none() {
        show_status(document, "Falta el lienzo del panel en la página.");
    }
    canvas
}

/// Semilla del motor a partir del reloj del navegador (como `live_seed` en escritorio).
pub fn seed() -> u64 {
    let nanos = web_time::SystemTime::now()
        .duration_since(web_time::UNIX_EPOCH)
        .ok()
        .map(|elapsed| elapsed.as_nanos());
    crate::seed_from_nanos(nanos)
}

/// Registra el resultado de abrir Web Audio. Sin audio la app sigue («Sin audio», FR-013).
pub fn audio_or_log(started: Result<AudioOutput, AudioError>) -> Option<AudioOutput> {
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

/// Texto de la cabecera para el audio abierto, como en escritorio.
pub fn audio_label(audio: Option<&AudioOutput>) -> Option<String> {
    audio.map(|output| {
        let info = output.info();
        crate::audio_label(&info.device, info.sample_rate.hz())
    })
}

/// Oculta la portada y arranca `eframe` en el `<canvas>` con el panel que crea `make_panel`
/// (ya con el tema aplicado). Le da el foco al lienzo para el teclado de la computadora.
pub fn run_panel<P: Panel + 'static>(
    document: &Document,
    canvas: HtmlCanvasElement,
    midi_ports: midi::PortNames,
    audio: Option<AudioOutput>,
    make_panel: impl FnOnce() -> P + 'static,
) {
    if let Some(cover) = element::<HtmlElement>(document, COVER_ID) {
        let _ = cover.style().set_property("display", "none");
    }
    let document = document.clone();
    let focus = canvas.clone();
    wasm_bindgen_futures::spawn_local(async move {
        let runner = eframe::WebRunner::new();
        let started = runner
            .start(
                canvas,
                eframe::WebOptions::default(),
                Box::new(move |cc| {
                    sinte_gui::theme::apply(&cc.egui_ctx);
                    Ok(Box::new(WebApp::new(make_panel(), midi_ports, audio)))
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
