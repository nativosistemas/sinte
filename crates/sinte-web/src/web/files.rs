//! Archivos del navegador para los paneles SAMPLER (specs 017 y 018): LOAD abre el selector
//! de archivos y lo que se suelta sobre el panel se lee aquí. El WAV se lee con la API de
//! archivos (`File`) y se entrega a `SampleLoader::load_bytes`.

use eframe::egui::DroppedFileHandle;
use sinte_core::sampler::SampleErrorKind;
use sinte_gui::sampler::BrowserFiles;
use sinte_preset::sampler::loader::{LoadOrigin, SampleLoader};
use std::sync::Arc;
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::{File, HtmlInputElement};

/// Id del `<input type="file">` oculto que abre el botón LOAD.
const FILE_INPUT_ID: &str = "sample-file";
/// Tipos que ofrece el selector de archivos.
const FILE_ACCEPT: &str = ".wav,.WAV,audio/wav,audio/x-wav,audio/wave";

/// Archivos del navegador para el panel de un cargador: LOAD abre el selector y lo soltado se
/// lee aquí.
pub struct WebFiles {
    loader: Arc<SampleLoader>,
}

impl WebFiles {
    /// Acceso a archivos que carga en `loader`.
    pub fn new(loader: Arc<SampleLoader>) -> Self {
        Self { loader }
    }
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
