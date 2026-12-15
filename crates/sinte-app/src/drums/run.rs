//! Modo en vivo de `sinte-drums`: estado compartido, motor, audio, MIDI, monitor y panel.

use crate::cli::PlayArgs;
use crate::run::{live_seed, try_audio_with, try_midi};
use anyhow::anyhow;
use sinte_audio::{spawn_monitor, start_output_with};
use sinte_core::constants::EVENT_QUEUE_CAPACITY;
use sinte_core::drums::{DrumMachine, DrumParamId, DrumShared};
use sinte_core::{EngineMetrics, ParamSource, event_queue};
use sinte_gui::drums::DrumsContext;
use sinte_preset::drums::drum_library;
use std::sync::Arc;
use std::time::Duration;

/// Estado inicial de la app suelta: SEQ encendido (FR-918; en el plugin empieza apagado).
pub fn new_shared(metrics: Arc<EngineMetrics>) -> Arc<DrumShared> {
    let shared = Arc::new(DrumShared::new(metrics));
    // 1 siempre es válido para un interruptor.
    let _ = shared.params.set(DrumParamId::Seq, 1.0);
    shared
}

/// Ejecuta el modo en vivo (panel + audio + MIDI + monitor).
///
/// # Errors
/// Si no se puede crear la ventana o el hilo monitor.
pub fn play(args: &PlayArgs) -> anyhow::Result<()> {
    let metrics = Arc::new(EngineMetrics::new());
    let shared = new_shared(Arc::clone(&metrics));
    let (gui_tx, gui_rx) = event_queue(EVENT_QUEUE_CAPACITY, Arc::clone(&metrics));
    let (midi_tx, midi_rx) = event_queue(EVENT_QUEUE_CAPACITY, Arc::clone(&metrics));

    let midi = try_midi(args, midi_tx);
    let audio = {
        let shared = Arc::clone(&shared);
        let metrics = Arc::clone(&metrics);
        let seed = live_seed();
        try_audio_with(move || {
            let params = Arc::clone(&shared);
            start_output_with(params, vec![gui_rx, midi_rx], metrics, move |sample_rate| {
                let mut machine = DrumMachine::new(sample_rate, seed, Arc::clone(&shared));
                machine.set_params_immediate(&shared.snapshot());
                machine
            })
        })
    };
    let _monitor = spawn_monitor(
        Arc::clone(&metrics),
        Duration::from_secs(args.metrics_interval),
    )?;

    let context = DrumsContext {
        shared,
        notes: Box::new(gui_tx),
        audio_device: audio.as_ref().map(|a| a.description.clone()),
        midi_port: midi.as_ref().map(|m| m.port().to_owned()),
        screenshot: args.screenshot.clone(),
        host_transport: false,
        presets: crate::run::preset_library().and_then(|lib| lib.dir().map(drum_library)),
    };
    sinte_gui::drums::run(context).map_err(|e| anyhow!("no se pudo abrir la ventana: {e}"))?;
    drop(audio);
    drop(midi);
    Ok(())
}
