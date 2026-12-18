//! Sinte Studio en el navegador (spec 018): el estudio con sus pistas SINTE, DRUMS y SAMPLER,
//! proyectos en `localStorage` y EXPORT como descarga de un WAV.
//!
//! Las pistas usan los presets y kits de usuario de los otros programas web (mismas claves de
//! `localStorage`), como en escritorio comparten el directorio de presets. El navegador no da
//! hilos: el WAV se renderiza en el hilo de la página (la GUI espera) y se arma entero en
//! memoria antes de descargarlo, por eso tiene un máximo (`WEB_EXPORT_MAX_SECONDS`).

use super::app::Panel;
use super::files::WebFiles;
use super::{midi, start, storage};
use eframe::egui::Ui;
use sinte_audio::{StreamRequest, start_output_requested};
use sinte_core::constants::{
    EVENT_QUEUE_CAPACITY, STUDIO_MAX_TRACKS, WEB_EXPORT_MAX_SECONDS, WEB_EXPORT_SAMPLE_RATE_HZ,
    WEB_EXPORT_TAIL_SECONDS,
};
use sinte_core::singer::LyricSender;
use sinte_core::studio::{StudioEngine, StudioShared, TrackIndex, recorder_channel, song_channel};
use sinte_core::{EngineMetrics, SampleRate, StereoFrame, event_queue};
use sinte_gui::sampler::BrowserFiles;
use sinte_gui::studio::{Exporter, StudioApp, StudioContext, StudioLibraries};
use sinte_preset::sampler::loader::SampleLoader;
use sinte_preset::studio::render::{engine_with_samplers, export_frames, write_wav};
use sinte_preset::studio::{Project, ProjectLibrary};
use std::cell::RefCell;
use std::io::Cursor;
use std::rc::Rc;
use std::sync::Arc;
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;
use web_sys::{Blob, BlobPropertyBag, HtmlAnchorElement, Url};

/// Frames por bloque del render de la exportación.
const EXPORT_BLOCK_FRAMES: usize = 512;
/// Milisegundos que se mantiene la URL del WAV descargado antes de liberarla.
const DOWNLOAD_URL_LIFETIME_MS: i32 = 60_000;
/// Mensaje si el navegador no deja descargar.
const DOWNLOAD_FAILED: &str = "El navegador no dejó descargar el WAV";

/// Punto de entrada del binario `sinte-studio-web`.
pub fn main() {
    start::boot("studio", launch);
}

/// Crea el estudio, audio, MIDI y panel. Se llama dentro del clic (gesto del usuario).
fn launch(document: &web_sys::Document) {
    let Some(canvas) = start::canvas(document) else {
        return;
    };
    let metrics = Arc::new(EngineMetrics::new());
    let shared = Arc::new(StudioShared::new(Arc::clone(&metrics)));
    let (gui_tx, gui_rx) = event_queue(EVENT_QUEUE_CAPACITY, Arc::clone(&metrics));
    let (midi_tx, midi_rx) = event_queue(EVENT_QUEUE_CAPACITY, Arc::clone(&metrics));
    let (songs, song_rx) = song_channel();
    let (record_tx, record_rx) = recorder_channel(Arc::clone(&metrics));
    // Un cargador por pista; sin hilos, cargan en el hilo que llama.
    let samplers: Vec<Arc<SampleLoader>> = (0..STUDIO_MAX_TRACKS)
        .map(|_| Arc::new(SampleLoader::detached()))
        .collect();

    let seed = start::seed();
    let engine_shared = Arc::clone(&shared);
    let engine_samplers = samplers.clone();
    let mut lyrics: Vec<Option<LyricSender>> = Vec::new();
    let engine_lyrics = &mut lyrics;
    let audio = start::audio_or_log(start_output_requested(
        Arc::clone(&shared),
        vec![gui_rx, midi_rx],
        metrics,
        StreamRequest::WEB,
        move |sample_rate| {
            let mut engine =
                StudioEngine::new(sample_rate, seed, engine_shared, song_rx, Some(record_tx));
            *engine_lyrics = lyric_senders(&mut engine);
            engine_with_samplers(engine, &engine_samplers)
        },
    ));
    let midi_ports = Rc::new(RefCell::new(Vec::new()));
    midi::connect(midi_tx, Rc::clone(&midi_ports));

    let libraries = StudioLibraries {
        synth: storage::library(crate::PRESET_KEY_PREFIX),
        drums: storage::library(crate::DRUMS_KIT_KEY_PREFIX),
        sampler: storage::library(crate::SAMPLER_PRESET_KEY_PREFIX),
        singer: storage::library(crate::SINGER_PRESET_KEY_PREFIX),
        projects: storage::store(crate::STUDIO_PROJECT_KEY_PREFIX)
            .map(|store| ProjectLibrary::in_store(store, crate::STUDIO_PROJECT_KEY_PREFIX)),
    };
    let context = StudioContext {
        shared,
        songs,
        recorder: record_rx,
        notes: Box::new(gui_tx),
        audio_device: start::audio_label(audio.as_ref()),
        midi_port: None,
        screenshot: None,
        libraries,
        exporter: Some(exporter(samplers.clone())),
        browser_files: Some(Arc::new(|loader: &Arc<SampleLoader>| {
            Box::new(WebFiles::new(Arc::clone(loader))) as Box<dyn BrowserFiles>
        })),
        project: None,
        samplers: samplers.clone(),
        // Sinte Voz en el navegador queda para su propia spec (spec 022, «Fuera de alcance»).
        lyrics,
    };
    start::run_panel(document, canvas, midi_ports, audio, move || StudioPanel {
        app: StudioApp::new(context),
        samplers,
    });
}

/// La letra en vivo de cada pista VOZ (spec 022). El motor se crea dentro de
/// `start_output_requested`, así que las colas vuelven antes de abrir el panel.
fn lyric_senders(engine: &mut StudioEngine) -> Vec<Option<LyricSender>> {
    TrackIndex::all()
        .map(|t| engine.take_lyric_sender(t))
        .collect()
}

/// El estudio más el mantenimiento que en escritorio hacen los hilos de los cargadores.
struct StudioPanel {
    app: StudioApp,
    samplers: Vec<Arc<SampleLoader>>,
}

impl Panel for StudioPanel {
    fn show(&mut self, ui: &mut Ui) {
        for loader in &self.samplers {
            loader.service();
        }
        self.app.show(ui);
    }

    fn set_midi_port(&mut self, port: Option<String>) {
        self.app.set_midi_port(port);
    }
}

/// Exportador del botón EXPORT: renderiza el proyecto a un WAV de 48 kHz en memoria, con los
/// samples que ya tienen cargados las pistas, y lo descarga.
fn exporter(samplers: Vec<Arc<SampleLoader>>) -> Exporter {
    Arc::new(move |project: Project| {
        let sample_rate =
            SampleRate::for_render(WEB_EXPORT_SAMPLE_RATE_HZ).map_err(|error| error.to_string())?;
        let tail = u64::from(WEB_EXPORT_SAMPLE_RATE_HZ) * u64::from(WEB_EXPORT_TAIL_SECONDS);
        let total = export_frames(&project, sample_rate, tail, WEB_EXPORT_MAX_SECONDS)
            .map_err(|limit| limit.to_string())?;
        let file_name = crate::export_file_name(&project.name);
        tracing::info!(event = "studio_export_started", output = %file_name, frames = total);
        let started = web_time::Instant::now();
        let mut wav = Cursor::new(Vec::new());
        let mut block = [StereoFrame::SILENCE; EXPORT_BLOCK_FRAMES];
        let frames = write_wav(
            &project,
            sample_rate,
            total,
            Some(samplers.as_slice()),
            &mut block,
            &mut wav,
        )
        .map_err(|error| format!("No se pudo crear el WAV: {error}"))?;
        download(&file_name, wav.get_ref())?;
        let elapsed_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
        tracing::info!(
            event = "studio_export_finished",
            output = %file_name,
            frames,
            elapsed_ms
        );
        let seconds = frames / u64::from(WEB_EXPORT_SAMPLE_RATE_HZ);
        Ok(format!("Descargado «{file_name}» ({seconds} s)"))
    })
}

/// Ofrece `bytes` como descarga llamada `file_name` (un `<a download>` sobre un `Blob`).
fn download(file_name: &str, bytes: &[u8]) -> Result<(), String> {
    let window = web_sys::window().ok_or(DOWNLOAD_FAILED)?;
    let document = window.document().ok_or(DOWNLOAD_FAILED)?;
    let data = js_sys::Uint8Array::new_from_slice(bytes);
    let parts = js_sys::Array::of1(&data);
    let options = BlobPropertyBag::new();
    options.set_type("audio/wav");
    let blob = Blob::new_with_u8_array_sequence_and_options(&parts, &options)
        .map_err(|_| DOWNLOAD_FAILED)?;
    let url = Url::create_object_url_with_blob(&blob).map_err(|_| DOWNLOAD_FAILED)?;
    let anchor = document
        .create_element("a")
        .ok()
        .and_then(|element| element.dyn_into::<HtmlAnchorElement>().ok())
        .ok_or(DOWNLOAD_FAILED)?;
    anchor.set_href(&url);
    anchor.set_download(file_name);
    anchor.click();
    // La descarga empieza después del clic: la URL se libera más tarde.
    let release = Closure::once(move || {
        let _ = Url::revoke_object_url(&url);
    });
    let _ = window.set_timeout_with_callback_and_timeout_and_arguments_0(
        release.as_ref().unchecked_ref(),
        DOWNLOAD_URL_LIFETIME_MS,
    );
    release.forget();
    Ok(())
}
