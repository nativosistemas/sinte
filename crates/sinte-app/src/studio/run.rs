//! Modo en vivo de `sinte-studio`: estado compartido, colas, motor, audio, MIDI, monitor,
//! exportador y ventana.

use super::cli::StudioPlayArgs;
use super::render::export_project;
use crate::run::{live_seed, try_audio_with, try_midi};
use anyhow::anyhow;
use sinte_audio::{spawn_monitor, start_output_with};
use sinte_core::constants::EVENT_QUEUE_CAPACITY;
use sinte_core::studio::{StudioEngine, StudioShared, recorder_channel, song_channel};
use sinte_core::{EngineMetrics, event_queue};
use sinte_gui::studio::{Exporter, StudioContext};
use sinte_preset::studio::Project;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

/// Exportador del botón EXPORT: WAV de 48 kHz junto al proyecto.
pub fn exporter() -> Exporter {
    Arc::new(|project: Project, path: PathBuf| {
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

    let midi = try_midi(&args.play, midi_tx);
    let audio = {
        let shared = Arc::clone(&shared);
        let metrics = Arc::clone(&metrics);
        let seed = live_seed();
        try_audio_with(move || {
            let params = Arc::clone(&shared);
            start_output_with(params, vec![gui_rx, midi_rx], metrics, move |sample_rate| {
                StudioEngine::new(sample_rate, seed, shared, song_rx, Some(record_tx))
            })
        })
    };
    let _monitor = spawn_monitor(
        Arc::clone(&metrics),
        Duration::from_secs(args.play.metrics_interval),
    )?;
    let presets_dir = crate::run::preset_library().map(|lib| lib.dir().to_path_buf());
    let context = StudioContext {
        shared,
        songs,
        recorder: record_rx,
        notes: Box::new(gui_tx),
        audio_device: audio.as_ref().map(|a| a.description.clone()),
        midi_port: midi.as_ref().map(|m| m.port().to_owned()),
        screenshot: args.play.screenshot.clone(),
        presets_dir,
        exporter: Some(exporter()),
        project,
    };
    sinte_gui::studio::run(context).map_err(|e| anyhow!("no se pudo abrir la ventana: {e}"))?;
    drop(audio);
    drop(midi);
    Ok(())
}
