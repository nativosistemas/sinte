//! Métricas del motor publicadas con atómicos (Principio VI).
//!
//! El hilo de audio solo escribe en atómicos; los hilos no-RT (monitor, GUI) los leen.

use std::sync::atomic::{AtomicU8, AtomicU32, AtomicU64, Ordering};

/// Estado del stream de audio.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum StreamState {
    /// Sin stream (aún no arrancado o sin dispositivo).
    Stopped = 0,
    /// Stream en marcha.
    Running = 1,
    /// El stream falló (dispositivo desconectado, error del backend).
    Failed = 2,
}

impl StreamState {
    const fn from_u8(v: u8) -> Self {
        match v {
            1 => Self::Running,
            2 => Self::Failed,
            _ => Self::Stopped,
        }
    }
}

/// Categoría del último error de stream.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum StreamErrorKind {
    /// Sin errores.
    #[default]
    None = 0,
    /// Underrun/overrun del búfer (xrun).
    Xrun = 1,
    /// Dispositivo o servidor de audio perdido: el stream deja de funcionar.
    DeviceLost = 2,
    /// Otro error del backend.
    Backend = 3,
}

impl StreamErrorKind {
    const fn from_u8(v: u8) -> Self {
        match v {
            1 => Self::Xrun,
            2 => Self::DeviceLost,
            3 => Self::Backend,
            _ => Self::None,
        }
    }

    /// Nombre estable para logs.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Xrun => "xrun",
            Self::DeviceLost => "device_lost",
            Self::Backend => "backend",
        }
    }
}

/// Contadores y medidas de salud del motor.
#[derive(Debug)]
pub struct EngineMetrics {
    callbacks: AtomicU64,
    frames: AtomicU64,
    stream_errors: AtomicU64,
    dropped_events: AtomicU64,
    load_permille: AtomicU32,
    peak_load_permille: AtomicU32,
    state: AtomicU8,
    last_error: AtomicU8,
    active_voices: AtomicU8,
    /// Pico de salida por canal desde la última lectura (bits de un `f32` ≥ 0).
    output_peak: [AtomicU32; 2],
}

/// Copia coherente-por-campo de las métricas, para logs y GUI.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MetricsSnapshot {
    /// Callbacks de audio ejecutados.
    pub callbacks: u64,
    /// Frames renderizados.
    pub frames: u64,
    /// Errores de stream (xruns, desconexiones…).
    pub stream_errors: u64,
    /// Eventos de nota descartados por cola llena.
    pub dropped_events: u64,
    /// Carga DSP del último callback, en por mil.
    pub load_permille: u32,
    /// Categoría del último error de stream.
    pub last_error: StreamErrorKind,
    /// Voces sonando al final del último callback.
    pub active_voices: u8,
}

impl Default for EngineMetrics {
    fn default() -> Self {
        Self::new()
    }
}

impl EngineMetrics {
    /// Métricas a cero, estado `Stopped`.
    pub const fn new() -> Self {
        Self {
            callbacks: AtomicU64::new(0),
            frames: AtomicU64::new(0),
            stream_errors: AtomicU64::new(0),
            dropped_events: AtomicU64::new(0),
            load_permille: AtomicU32::new(0),
            peak_load_permille: AtomicU32::new(0),
            state: AtomicU8::new(StreamState::Stopped as u8),
            last_error: AtomicU8::new(StreamErrorKind::None as u8),
            active_voices: AtomicU8::new(0),
            output_peak: [AtomicU32::new(0), AtomicU32::new(0)],
        }
    }

    /// Acumula el pico de salida `|muestra|` de cada canal (RT-safe, wait-free).
    ///
    /// Para `f32` finitos y no negativos el orden de los bits coincide con el numérico, así
    /// que el máximo se acumula con `fetch_max` sobre los bits. Los valores no finitos se
    /// ignoran.
    pub fn record_output_peak(&self, left: f32, right: f32) {
        for (slot, value) in self.output_peak.iter().zip([left, right]) {
            let magnitude = value.abs();
            if magnitude.is_finite() {
                slot.fetch_max(magnitude.to_bits(), Ordering::Relaxed);
            }
        }
    }

    /// Devuelve el pico de salida `(L, R)` desde la última llamada y lo reinicia.
    pub fn take_output_peak(&self) -> (f32, f32) {
        let [left, right] = &self.output_peak;
        (
            f32::from_bits(left.swap(0, Ordering::Relaxed)),
            f32::from_bits(right.swap(0, Ordering::Relaxed)),
        )
    }

    /// Registra un callback de audio (RT-safe, wait-free).
    pub fn record_callback(&self, frames: u64, elapsed_ns: u64, budget_ns: u64) {
        let load = load_permille(elapsed_ns, budget_ns);
        self.callbacks.fetch_add(1, Ordering::Relaxed);
        self.frames.fetch_add(frames, Ordering::Relaxed);
        self.load_permille.store(load, Ordering::Relaxed);
        self.peak_load_permille.fetch_max(load, Ordering::Relaxed);
    }

    /// Registra un error del stream (wait-free). `DeviceLost` marca el stream como `Failed`.
    pub fn record_stream_error(&self, kind: StreamErrorKind) {
        self.stream_errors.fetch_add(1, Ordering::Relaxed);
        self.last_error.store(kind as u8, Ordering::Relaxed);
        if kind == StreamErrorKind::DeviceLost {
            self.set_state(StreamState::Failed);
        }
    }

    /// Publica cuántas voces suenan (RT-safe, wait-free). Satura a `u8::MAX`.
    pub fn set_active_voices(&self, voices: usize) {
        let voices = u8::try_from(voices).unwrap_or(u8::MAX);
        self.active_voices.store(voices, Ordering::Relaxed);
    }

    /// Registra un evento descartado por cola llena.
    pub fn record_dropped_event(&self) {
        self.dropped_events.fetch_add(1, Ordering::Relaxed);
    }

    /// Cambia el estado del stream.
    pub fn set_state(&self, state: StreamState) {
        self.state.store(state as u8, Ordering::Relaxed);
    }

    /// Estado actual del stream.
    pub fn state(&self) -> StreamState {
        StreamState::from_u8(self.state.load(Ordering::Relaxed))
    }

    /// Lee todas las métricas.
    pub fn snapshot(&self) -> MetricsSnapshot {
        MetricsSnapshot {
            callbacks: self.callbacks.load(Ordering::Relaxed),
            frames: self.frames.load(Ordering::Relaxed),
            stream_errors: self.stream_errors.load(Ordering::Relaxed),
            dropped_events: self.dropped_events.load(Ordering::Relaxed),
            load_permille: self.load_permille.load(Ordering::Relaxed),
            last_error: StreamErrorKind::from_u8(self.last_error.load(Ordering::Relaxed)),
            active_voices: self.active_voices.load(Ordering::Relaxed),
        }
    }

    /// Devuelve el pico de carga desde la última llamada y lo reinicia.
    pub fn take_peak_load_permille(&self) -> u32 {
        self.peak_load_permille.swap(0, Ordering::Relaxed)
    }
}

/// Carga DSP en por mil (`elapsed / budget · 1000`), saturada; 0 si el presupuesto es 0.
pub fn load_permille(elapsed_ns: u64, budget_ns: u64) -> u32 {
    if budget_ns == 0 {
        return 0;
    }
    let permille = u128::from(elapsed_ns) * 1000 / u128::from(budget_ns);
    u32::try_from(permille).unwrap_or(u32::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn load_is_ratio_in_permille() {
        assert_eq!(load_permille(500, 1000), 500);
        assert_eq!(load_permille(2000, 1000), 2000);
        assert_eq!(load_permille(1, 0), 0);
        assert_eq!(load_permille(u64::MAX, 1), u32::MAX);
    }

    #[test]
    fn record_callback_accumulates_and_tracks_peak() {
        let m = EngineMetrics::new();
        m.record_callback(512, 100, 1000);
        m.record_callback(512, 300, 1000);
        m.record_callback(512, 200, 1000);
        let s = m.snapshot();
        assert_eq!(s.callbacks, 3);
        assert_eq!(s.frames, 1536);
        assert_eq!(s.load_permille, 200);
        assert_eq!(m.take_peak_load_permille(), 300);
        assert_eq!(m.take_peak_load_permille(), 0);
    }

    #[test]
    fn counters_and_state() {
        let m = EngineMetrics::default();
        assert_eq!(m.state(), StreamState::Stopped);
        m.set_state(StreamState::Running);
        assert_eq!(m.state(), StreamState::Running);
        m.set_state(StreamState::Failed);
        assert_eq!(m.state(), StreamState::Failed);
        m.record_stream_error(StreamErrorKind::Xrun);
        m.record_dropped_event();
        m.record_dropped_event();
        let s = m.snapshot();
        assert_eq!((s.stream_errors, s.dropped_events), (1, 2));
        assert_eq!(s.last_error, StreamErrorKind::Xrun);
        assert_eq!(s.last_error.as_str(), "xrun");
    }

    #[test]
    fn active_voices_are_published_and_saturate() {
        let m = EngineMetrics::new();
        assert_eq!(m.snapshot().active_voices, 0);
        m.set_active_voices(3);
        assert_eq!(m.snapshot().active_voices, 3);
        m.set_active_voices(1_000);
        assert_eq!(m.snapshot().active_voices, u8::MAX);
    }

    #[test]
    fn device_lost_fails_the_stream() {
        let m = EngineMetrics::new();
        m.set_state(StreamState::Running);
        m.record_stream_error(StreamErrorKind::DeviceLost);
        assert_eq!(m.state(), StreamState::Failed);
        assert_eq!(m.snapshot().last_error.as_str(), "device_lost");
    }

    #[test]
    fn output_peak_accumulates_the_maximum_and_resets() {
        let m = EngineMetrics::new();
        assert_eq!(m.take_output_peak(), (0.0, 0.0));
        m.record_output_peak(0.25, -0.5);
        m.record_output_peak(-0.75, 0.1);
        m.record_output_peak(f32::NAN, f32::INFINITY);
        assert_eq!(m.take_output_peak(), (0.75, 0.5));
        assert_eq!(m.take_output_peak(), (0.0, 0.0), "leer reinicia");
    }
}
