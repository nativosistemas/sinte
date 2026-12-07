//! Raíz de composición del modo en vivo: crea las dependencias, las conecta y degrada con
//! elegancia si no hay audio o MIDI (FR-013).

use crate::cli::PlayArgs;
use anyhow::anyhow;
use sinte_audio::{
    AudioError, AudioOutput, MidiConnection, connect_midi, spawn_monitor, start_output,
};
use sinte_core::constants::EVENT_QUEUE_CAPACITY;
use sinte_core::{EngineMetrics, EventConsumer, EventProducer, ParamStore, event_queue};
use sinte_gui::GuiContext;
use std::sync::{Arc, mpsc};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Semilla para el modo en vivo (no criptográfica: solo ruido y PHASE RAND).
pub fn live_seed() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(1, |d| u64::try_from(d.as_nanos()).unwrap_or(1))
}

/// Conecta el MIDI según `args`; sin MIDI la aplicación sigue (FR-013).
pub fn try_midi(args: &PlayArgs, producer: EventProducer) -> Option<MidiConnection> {
    if args.no_midi {
        return None;
    }
    match connect_midi(args.midi_port.as_deref(), producer) {
        Ok(connection) => {
            tracing::info!(event = "midi_connected", port = connection.port());
            Some(connection)
        }
        Err(error) => {
            tracing::warn!(event = "midi_unavailable", reason = %error);
            None
        }
    }
}

/// Tiempo máximo de espera para abrir el dispositivo de audio. Algunos servidores de sonido
/// (p. ej. `PulseAudio` de `WSLg` tras perder la conexión RDP) dejan `snd_pcm_open` bloqueado
/// para siempre; con este límite la GUI se abre igualmente en modo «Sin audio» (FR-013).
const AUDIO_START_TIMEOUT: Duration = Duration::from_secs(4);

/// Stream de audio vivo en su propio hilo (el `cpal::Stream` no es `Send`: debe soltarse en
/// el hilo que lo creó). Al soltar este valor el hilo suelta el stream y termina.
pub struct AudioHandle {
    /// Dispositivo y frecuencia, para la cabecera.
    pub description: String,
    _stop: mpsc::Sender<()>,
}

fn try_audio(
    params: &Arc<ParamStore>,
    consumers: Vec<EventConsumer>,
    metrics: &Arc<EngineMetrics>,
) -> Option<AudioHandle> {
    let params = Arc::clone(params);
    let metrics = Arc::clone(metrics);
    try_audio_with(move || start_output(params, consumers, metrics, live_seed()))
}

/// Abre el audio en su propio hilo con `start` (cualquier motor), con el límite de
/// `AUDIO_START_TIMEOUT`. Sin audio devuelve `None` y la aplicación sigue (FR-013).
pub fn try_audio_with(
    start: impl FnOnce() -> Result<AudioOutput, AudioError> + Send + 'static,
) -> Option<AudioHandle> {
    let (ready_tx, ready_rx) = mpsc::channel::<Result<String, String>>();
    let (stop_tx, stop_rx) = mpsc::channel::<()>();
    let spawned = std::thread::Builder::new()
        .name("audio-output".to_owned())
        .spawn(move || {
            let output = match start() {
                Ok(output) => output,
                Err(error) => {
                    let _ = ready_tx.send(Err(error.to_string()));
                    return;
                }
            };
            let info = output.info();
            tracing::info!(
                event = "audio_stream_started",
                device = %info.device,
                sample_rate = info.sample_rate.hz(),
                channels = info.channels,
                sample_format = %info.sample_format,
                buffer_size = %info.buffer_size,
            );
            let description = format!("{} · {} Hz", info.device, info.sample_rate.hz());
            // Si la GUI ya no espera (tiempo agotado), se suelta el stream de inmediato.
            if ready_tx.send(Ok(description)).is_ok() {
                // Bloquea hasta que se suelta `AudioHandle` (fin de la app).
                let _ = stop_rx.recv();
            }
            drop(output);
        });
    if let Err(error) = spawned {
        tracing::error!(event = "audio_unavailable", reason = %error);
        return None;
    }
    match ready_rx.recv_timeout(AUDIO_START_TIMEOUT) {
        Ok(Ok(description)) => Some(AudioHandle {
            description,
            _stop: stop_tx,
        }),
        Ok(Err(reason)) => {
            tracing::error!(event = "audio_unavailable", reason = %reason);
            None
        }
        Err(mpsc::RecvTimeoutError::Timeout) => {
            tracing::error!(
                event = "audio_unavailable",
                reason = %format!(
                    "el dispositivo de audio no respondió en {} s (¿servidor de sonido colgado?)",
                    AUDIO_START_TIMEOUT.as_secs()
                ),
            );
            None
        }
        Err(mpsc::RecvTimeoutError::Disconnected) => {
            tracing::error!(
                event = "audio_unavailable",
                reason = "el hilo de audio terminó"
            );
            None
        }
    }
}

/// Ejecuta el modo en vivo (GUI + audio + MIDI + monitor).
///
/// # Errors
/// Si no se puede crear la ventana o el hilo monitor.
pub fn play(args: &PlayArgs) -> anyhow::Result<()> {
    let metrics = Arc::new(EngineMetrics::new());
    let params = Arc::new(ParamStore::new());
    let (gui_tx, gui_rx) = event_queue(EVENT_QUEUE_CAPACITY, Arc::clone(&metrics));
    let (midi_tx, midi_rx) = event_queue(EVENT_QUEUE_CAPACITY, Arc::clone(&metrics));

    let midi = try_midi(args, midi_tx);
    let audio = try_audio(&params, vec![gui_rx, midi_rx], &metrics);
    let _monitor = spawn_monitor(
        Arc::clone(&metrics),
        Duration::from_secs(args.metrics_interval),
    )?;

    let context = GuiContext {
        params,
        notes: Box::new(gui_tx),
        metrics,
        audio_device: audio.as_ref().map(|a| a.description.clone()),
        midi_port: midi.as_ref().map(|m| m.port().to_owned()),
        screenshot: args.screenshot.clone(),
        presets: preset_library(),
    };
    sinte_gui::run(context).map_err(|e| anyhow!("no se pudo abrir la ventana: {e}"))?;
    drop(audio);
    drop(midi);
    Ok(())
}

/// Biblioteca de presets de usuario según el entorno (spec 005).
pub fn preset_library() -> Option<sinte_preset::PresetLibrary> {
    let library = sinte_preset::default_dir().map(sinte_preset::PresetLibrary::new);
    if let Some(library) = &library {
        tracing::info!(event = "preset_dir", dir = %library.dir().display());
    } else {
        tracing::warn!(event = "preset_dir_unavailable");
    }
    library
}
