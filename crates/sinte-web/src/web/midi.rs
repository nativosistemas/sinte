//! Entrada Web MIDI (FR-1504, FR-1505). El parseo es el mismo que en nativo
//! ([`sinte_core::parse_midi`]); los eventos van a la cola SPSC propia del MIDI.
//!
//! El navegador concede el acceso de forma asíncrona (puede preguntar al usuario). Sin
//! permiso o sin Web MIDI la app sigue sin MIDI (FR-013).

use sinte_core::{EventProducer, NoteSink, parse_midi};
use std::cell::RefCell;
use std::rc::Rc;
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;
use web_sys::{MidiAccess, MidiInput, MidiMessageEvent, MidiOptions};

/// Nombres de las entradas MIDI conectadas, compartidos con el panel.
pub type PortNames = Rc<RefCell<Vec<String>>>;

/// Pide acceso a Web MIDI (sin `SysEx`) y conecta todas las entradas a `producer`. Cuando se
/// conecta o desconecta un dispositivo se vuelve a recorrer la lista.
pub fn connect(producer: EventProducer, ports: PortNames) {
    let Some(promise) = request_access() else {
        tracing::warn!(
            event = "midi_unavailable",
            reason = "el navegador no tiene Web MIDI"
        );
        return;
    };
    wasm_bindgen_futures::spawn_local(async move {
        let Ok(access) = JsFuture::from(promise).await else {
            tracing::warn!(event = "midi_unavailable", reason = "acceso denegado");
            return;
        };
        if let Ok(access) = access.dyn_into::<MidiAccess>() {
            listen(&access, producer, &ports);
        } else {
            tracing::warn!(event = "midi_unavailable", reason = "respuesta inesperada");
        }
    });
}

fn request_access() -> Option<js_sys::Promise> {
    let navigator = web_sys::window()?.navigator();
    let options = MidiOptions::new();
    options.set_sysex(false);
    navigator.request_midi_access_with_options(&options).ok()
}

/// Conecta las entradas actuales y vuelve a hacerlo en cada cambio de dispositivos. Los
/// closures viven lo que la página (se sueltan con `forget`: la app no se cierra sin ella).
fn listen(access: &MidiAccess, producer: EventProducer, ports: &PortNames) {
    let producer = RefCell::new(producer);
    let on_message = Closure::<dyn FnMut(MidiMessageEvent)>::new(move |event: MidiMessageEvent| {
        let Ok(bytes) = event.data() else { return };
        if let Some(note_event) = parse_midi(&bytes) {
            // Si la cola está llena el descarte queda contado en las métricas.
            let _ = producer.borrow_mut().send(note_event);
        }
    });
    let handler: js_sys::Function = on_message
        .as_ref()
        .unchecked_ref::<js_sys::Function>()
        .clone();
    on_message.forget();
    attach(access, &handler, ports);

    let access_again = access.clone();
    let ports_again = Rc::clone(ports);
    let on_change = Closure::<dyn FnMut(JsValue)>::new(move |_event: JsValue| {
        attach(&access_again, &handler, &ports_again);
    });
    access.set_onstatechange(Some(on_change.as_ref().unchecked_ref()));
    on_change.forget();
}

/// Pone `handler` en todas las entradas y publica sus nombres.
fn attach(access: &MidiAccess, handler: &js_sys::Function, ports: &PortNames) {
    let mut names = Vec::new();
    for value in access.inputs().values() {
        let Ok(value) = value else { continue };
        let Ok(input) = value.dyn_into::<MidiInput>() else {
            continue;
        };
        input.set_onmidimessage(Some(handler));
        names.push(input.name().unwrap_or_else(|| "MIDI".to_owned()));
    }
    tracing::info!(event = "midi_connected", ports = names.len());
    *ports.borrow_mut() = names;
}
