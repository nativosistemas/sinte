//! Hilo monitor no-RT: lee `EngineMetrics` periódicamente y emite logs estructurados
//! (ver `contracts/logging-events.md`). Se detiene limpiamente al soltar el handle.

use sinte_core::constants::DSP_OVERLOAD_THRESHOLD_PERMILLE;
use sinte_core::{EngineMetrics, MetricsSnapshot, StreamErrorKind};
use std::sync::Arc;
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::thread::JoinHandle;
use std::time::Duration;

/// Resultado de comparar dos lecturas de métricas.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MonitorReport {
    /// Lectura actual.
    pub snapshot: MetricsSnapshot,
    /// Pico de carga del intervalo en por mil.
    pub peak_load_permille: u32,
    /// Errores de stream nuevos en el intervalo.
    pub new_stream_errors: u64,
    /// Eventos descartados nuevos en el intervalo.
    pub new_dropped_events: u64,
    /// `true` si el pico supera el umbral de sobrecarga.
    pub overloaded: bool,
}

/// Compara dos lecturas (función pura, testeable).
pub fn summarize(
    previous: &MetricsSnapshot,
    current: &MetricsSnapshot,
    peak_load_permille: u32,
) -> MonitorReport {
    MonitorReport {
        snapshot: *current,
        peak_load_permille,
        new_stream_errors: current.stream_errors.saturating_sub(previous.stream_errors),
        new_dropped_events: current
            .dropped_events
            .saturating_sub(previous.dropped_events),
        overloaded: peak_load_permille > DSP_OVERLOAD_THRESHOLD_PERMILLE,
    }
}

fn permille_to_pct(permille: u32) -> f64 {
    f64::from(permille) / 10.0
}

fn log_report(report: &MonitorReport) {
    let s = &report.snapshot;
    tracing::info!(
        event = "engine_metrics",
        callbacks = s.callbacks,
        frames = s.frames,
        stream_errors = s.stream_errors,
        dropped_events = s.dropped_events,
        active_voices = s.active_voices,
        peak_load_pct = permille_to_pct(report.peak_load_permille),
    );
    if report.overloaded {
        tracing::warn!(
            event = "dsp_overload",
            peak_load_pct = permille_to_pct(report.peak_load_permille),
            threshold_pct = permille_to_pct(DSP_OVERLOAD_THRESHOLD_PERMILLE),
        );
    }
    if report.new_stream_errors > 0 && s.last_error != StreamErrorKind::None {
        tracing::error!(
            event = "audio_stream_error",
            error = s.last_error.as_str(),
            count = report.new_stream_errors
        );
    }
    if report.new_dropped_events > 0 {
        tracing::warn!(
            event = "note_events_dropped",
            count = report.new_dropped_events
        );
    }
}

/// Handle del hilo monitor. Al soltarlo, el hilo termina y se espera su fin.
#[derive(Debug)]
pub struct MonitorHandle {
    stop: Option<Sender<()>>,
    thread: Option<JoinHandle<()>>,
}

impl Drop for MonitorHandle {
    fn drop(&mut self) {
        // Soltar el emisor despierta al hilo con `Disconnected`.
        self.stop.take();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// Lanza el hilo monitor.
///
/// # Errors
/// Error de E/S si el sistema no puede crear el hilo.
pub fn spawn_monitor(
    metrics: Arc<EngineMetrics>,
    interval: Duration,
) -> std::io::Result<MonitorHandle> {
    let (stop, stop_rx) = mpsc::channel::<()>();
    let thread = std::thread::Builder::new()
        .name("sinte-monitor".into())
        .spawn(move || {
            let mut previous = metrics.snapshot();
            // Cualquier mensaje o la desconexión del emisor detienen el hilo.
            while let Err(RecvTimeoutError::Timeout) = stop_rx.recv_timeout(interval) {
                let current = metrics.snapshot();
                log_report(&summarize(
                    &previous,
                    &current,
                    metrics.take_peak_load_permille(),
                ));
                previous = current;
            }
        })?;
    Ok(MonitorHandle {
        stop: Some(stop),
        thread: Some(thread),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn summarize_computes_deltas_and_overload() {
        let prev = MetricsSnapshot {
            stream_errors: 2,
            dropped_events: 1,
            ..Default::default()
        };
        let now = MetricsSnapshot {
            stream_errors: 5,
            dropped_events: 1,
            ..Default::default()
        };
        let r = summarize(&prev, &now, 850);
        assert_eq!(r.new_stream_errors, 3);
        assert_eq!(r.new_dropped_events, 0);
        assert!(r.overloaded);
        assert!(!summarize(&prev, &now, 800).overloaded);
    }

    #[test]
    fn monitor_stops_on_drop() {
        let metrics = Arc::new(EngineMetrics::new());
        let handle = spawn_monitor(metrics, Duration::from_millis(5)).unwrap();
        std::thread::sleep(Duration::from_millis(20));
        drop(handle); // no debe bloquearse
    }

    #[test]
    fn pct_conversion() {
        assert!((permille_to_pct(805) - 80.5).abs() < 1e-9);
    }
}
