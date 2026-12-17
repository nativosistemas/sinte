//! Modo en vivo de `sinte-studio`: estado compartido, colas, motor, audio, MIDI, monitor,
//! exportador y ventana.

use super::cli::StudioPlayArgs;
use super::render::export_project;
use crate::run::{live_seed, try_audio_with, try_midi};
use anyhow::anyhow;
use sinte_audio::{spawn_monitor, start_output_with};
use sinte_core::constants::EVENT_QUEUE_CAPACITY;
use sinte_core::constants::STUDIO_MAX_TRACKS;
use sinte_core::singer::LyricSender;
use sinte_core::studio::{StudioEngine, StudioShared, TrackIndex, recorder_channel, song_channel};
use sinte_core::{EngineMetrics, SampleRate, event_queue};
use sinte_gui::studio::{Exporter, StudioContext, StudioLibraries};
use sinte_preset::sampler::loader::{LoadOrigin, SampleLoader};
pub use sinte_preset::studio::render::engine_with_samplers;
use sinte_preset::studio::{Project, ProjectLibrary};
use std::sync::Arc;
use std::time::Duration;

/// Exportador del botón EXPORT: WAV de 48 kHz junto al proyecto, en `library`.
pub fn exporter(library: ProjectLibrary) -> Exporter {
    Arc::new(move |project: Project| {
        let path = library
            .wav_path_for(&project.name)
            .map_err(|e| e.to_string())?;
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        export_project(project, &path)
            .map(|summary| {
                let seconds = summary.frames / 48_000;
                format!("Exportado «{name}» ({seconds} s)")
            })
            .map_err(|e| e.to_string())
    })
}

/// Un cargador de samples por pista, con los samples del proyecto ya cargados
/// (antes de arrancar el audio).
fn project_samplers(project: Option<&Project>) -> Vec<Arc<SampleLoader>> {
    let samplers: Vec<Arc<SampleLoader>> = (0..STUDIO_MAX_TRACKS)
        .map(|_| Arc::new(SampleLoader::detached()))
        .collect();
    for (track, sample) in project.into_iter().flat_map(Project::sample_refs) {
        if let Some(loader) = samplers.get(track.get()) {
            let _ = loader.load_now(sample, LoadOrigin::Project);
        }
    }
    samplers
}

/// La letra en vivo de cada ranura (spec 022). El motor se crea al abrir el audio y las
/// devuelve por un canal.
fn lyric_senders(engine: &mut StudioEngine) -> Vec<Option<LyricSender>> {
    TrackIndex::all()
        .map(|t| engine.take_lyric_sender(t))
        .collect()
}

fn libraries() -> StudioLibraries {
    let presets_dir =
        crate::run::preset_library().and_then(|lib| lib.dir().map(std::path::Path::to_path_buf));
    StudioLibraries::in_dir(presets_dir.as_deref())
}

/// Ejecuta el modo en vivo.
///
/// # Errors
/// Proyecto inicial inválido, o si no se puede crear la ventana o el hilo monitor.
pub fn play(args: &StudioPlayArgs) -> anyhow::Result<()> {
    let project = args
        .project
        .as_deref()
        .map(sinte_preset::studio::library::load_path)
        .transpose()
        .map_err(|e| anyhow!("no se pudo abrir el proyecto: {e}"))?;
    let metrics = Arc::new(EngineMetrics::new());
    let shared = Arc::new(StudioShared::new(Arc::clone(&metrics)));
    let (gui_tx, gui_rx) = event_queue(EVENT_QUEUE_CAPACITY, Arc::clone(&metrics));
    let (midi_tx, midi_rx) = event_queue(EVENT_QUEUE_CAPACITY, Arc::clone(&metrics));
    let (songs, song_rx) = song_channel();
    let (record_tx, record_rx) = recorder_channel(Arc::clone(&metrics));
    let samplers = project_samplers(project.as_ref());

    let midi = try_midi(&args.play, midi_tx);
    let (lyric_tx, lyric_rx) = std::sync::mpsc::channel();
    let audio = {
        let shared = Arc::clone(&shared);
        let metrics = Arc::clone(&metrics);
        let seed = live_seed();
        let samplers = samplers.clone();
        try_audio_with(move || {
            let params = Arc::clone(&shared);
            start_output_with(
                params,
                vec![gui_rx, midi_rx],
                metrics,
                move |sample_rate: SampleRate| {
                    let mut engine =
                        StudioEngine::new(sample_rate, seed, shared, song_rx, Some(record_tx));
                    let _ = lyric_tx.send(lyric_senders(&mut engine));
                    engine_with_samplers(engine, &samplers)
                },
            )
        })
    };
    let _monitor = spawn_monitor(
        Arc::clone(&metrics),
        Duration::from_secs(args.play.metrics_interval),
    )?;
    let libraries = libraries();
    let context = StudioContext {
        shared,
        songs,
        recorder: record_rx,
        notes: Box::new(gui_tx),
        audio_device: audio.as_ref().map(|a| a.description.clone()),
        midi_port: midi.as_ref().map(|m| m.port().to_owned()),
        screenshot: args.play.screenshot.clone(),
        exporter: libraries.projects.clone().map(exporter),
        libraries,
        browser_files: None,
        project,
        samplers,
        lyrics: lyric_rx.try_recv().unwrap_or_default(),
    };
    sinte_gui::studio::run(context).map_err(|e| anyhow!("no se pudo abrir la ventana: {e}"))?;
    drop(audio);
    drop(midi);
    Ok(())
}
