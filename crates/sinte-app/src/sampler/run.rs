//! Modo en vivo de `sinte-sampler`: estado compartido, cargador, motor, audio, MIDI y panel.

use super::cli::SamplerPlayArgs;
use crate::run::{try_audio_with, try_midi};
use anyhow::{Context as _, anyhow};
use sinte_audio::{spawn_monitor, start_output_with};
use sinte_core::constants::EVENT_QUEUE_CAPACITY;
use sinte_core::sampler::{Sampler, SamplerShared};
use sinte_core::{EngineMetrics, ParamSource, event_queue};
use sinte_gui::sampler::SamplerContext;
use sinte_preset::sampler::loader::{LoadOrigin, SampleLoader, SampleRef};
use sinte_preset::sampler::{sampler_factory_presets, sampler_library};
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

/// `SampleRef` de una ruta de la línea de comandos.
///
/// # Errors
/// Si la ruta no es UTF-8 (no se podría guardar en un preset).
pub fn sample_ref(path: &Path) -> anyhow::Result<SampleRef> {
    path.to_str()
        .map(|p| SampleRef::Path(p.to_owned()))
        .ok_or_else(|| anyhow!("la ruta del sample no es UTF-8"))
}

/// Ejecuta el modo en vivo (panel + audio + MIDI + monitor).
///
/// # Errors
/// Si el sample de `--sample` no se puede cargar, o no se puede crear la ventana o el monitor.
pub fn play(args: &SamplerPlayArgs) -> anyhow::Result<()> {
    let metrics = Arc::new(EngineMetrics::new());
    let shared = Arc::new(SamplerShared::new(Arc::clone(&metrics)));
    let loader = Arc::new(SampleLoader::detached());
    if let Some(path) = &args.sample {
        // Sobre los parámetros de «Init» (los valores por defecto).
        loader
            .load_now(&sample_ref(path)?, LoadOrigin::Cli)
            .context("no se pudo cargar el sample")?;
    } else if let Some(init) = sampler_factory_presets().first() {
        // El sonido inicial es «Init», con su sample de fábrica.
        let _ = loader.apply_preset_now(init, &shared.params, LoadOrigin::Preset);
    }
    let (gui_tx, gui_rx) = event_queue(EVENT_QUEUE_CAPACITY, Arc::clone(&metrics));
    let (midi_tx, midi_rx) = event_queue(EVENT_QUEUE_CAPACITY, Arc::clone(&metrics));

    let midi = try_midi(&args.play, midi_tx);
    let audio = {
        let shared = Arc::clone(&shared);
        let metrics = Arc::clone(&metrics);
        let loader = Arc::clone(&loader);
        try_audio_with(move || {
            let params = Arc::clone(&shared);
            start_output_with(params, vec![gui_rx, midi_rx], metrics, move |sample_rate| {
                let (mut sampler, link) = Sampler::new(sample_rate, Arc::clone(&shared));
                sampler.set_params_immediate(&shared.snapshot());
                loader.attach(link);
                sampler
            })
        })
    };
    let _monitor = spawn_monitor(
        Arc::clone(&metrics),
        Duration::from_secs(args.play.metrics_interval),
    )?;

    let context = SamplerContext {
        shared,
        loader,
        notes: Box::new(gui_tx),
        audio_device: audio.as_ref().map(|a| a.description.clone()),
        midi_port: midi.as_ref().map(|m| m.port().to_owned()),
        screenshot: args.play.screenshot.clone(),
        presets: crate::run::preset_library().and_then(|lib| lib.dir().map(sampler_library)),
        accept_drops: true,
        browser_files: None,
    };
    sinte_gui::sampler::run(context).map_err(|e| anyhow!("no se pudo abrir la ventana: {e}"))?;
    drop(audio);
    drop(midi);
    Ok(())
}
