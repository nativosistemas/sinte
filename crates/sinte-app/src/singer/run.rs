//! Modo en vivo de `sinte-voz`: estado compartido, letra, motor, audio, MIDI y panel.

use super::cli::SingerPlayArgs;
use super::render::{apply_bank_args, load_preset_bank, resolve_preset};
use crate::run::{try_audio_with, try_midi};
use anyhow::anyhow;
use sinte_audio::{spawn_monitor, start_output_with};
use sinte_core::constants::EVENT_QUEUE_CAPACITY;
use sinte_core::singer::{Singer, SingerShared, lyric_link};
use sinte_core::{EngineMetrics, ParamSource, event_queue};
use sinte_gui::singer::SingerContext;
use sinte_preset::singer::{SingerPreset, singer_library};
use std::sync::Arc;
use std::time::Duration;

/// Ejecuta el modo en vivo (panel + audio + MIDI + monitor).
///
/// # Errors
/// Si el preset de `--preset` no existe, o no se puede crear la ventana o el monitor.
pub fn play(args: &SingerPlayArgs) -> anyhow::Result<()> {
    let metrics = Arc::new(EngineMetrics::new());
    let shared = Arc::new(SingerShared::new(Arc::clone(&metrics)));
    let mut preset = match &args.preset {
        Some(reference) => resolve_preset(reference)?,
        None => SingerPreset::from_store("", &shared.params),
    };
    apply_bank_args(&mut preset, &args.bank);
    preset.apply(&shared.params);
    // El banco se lee antes de abrir el audio (no-RT) y la voz arranca con él.
    let bank = load_preset_bank(&preset)?.map(|(bank, report)| {
        for warning in super::render::bank_warnings(&report) {
            eprintln!("aviso: {warning}");
        }
        bank
    });
    let (gui_tx, gui_rx) = event_queue(EVENT_QUEUE_CAPACITY, Arc::clone(&metrics));
    let (midi_tx, midi_rx) = event_queue(EVENT_QUEUE_CAPACITY, Arc::clone(&metrics));
    let (lyric_tx, lyric_rx) = std::sync::mpsc::channel();

    let midi = try_midi(&args.play, midi_tx);
    let audio = {
        let shared = Arc::clone(&shared);
        let metrics = Arc::clone(&metrics);
        try_audio_with(move || {
            let params = Arc::clone(&shared);
            start_output_with(params, vec![gui_rx, midi_rx], metrics, move |sample_rate| {
                let (sender, link) = lyric_link();
                let _ = lyric_tx.send(sender);
                let mut singer: Singer = Singer::new(sample_rate, Arc::clone(&shared), link);
                singer.set_params_immediate(&shared.snapshot());
                singer.set_bank_immediate(bank.clone());
                singer
            })
        })
    };
    let _monitor = spawn_monitor(
        Arc::clone(&metrics),
        Duration::from_secs(args.play.metrics_interval),
    )?;

    let context = SingerContext {
        shared,
        lyrics: lyric_rx.try_recv().ok(),
        notes: Box::new(gui_tx),
        audio_device: audio.as_ref().map(|a| a.description.clone()),
        midi_port: midi.as_ref().map(|m| m.port().to_owned()),
        screenshot: args.play.screenshot.clone(),
        presets: crate::run::preset_library().and_then(|lib| lib.dir().map(singer_library)),
        lyric: args.lyric.clone().unwrap_or_default(),
    };
    sinte_gui::singer::run(context).map_err(|e| anyhow!("no se pudo abrir la ventana: {e}"))?;
    drop(audio);
    drop(midi);
    Ok(())
}
