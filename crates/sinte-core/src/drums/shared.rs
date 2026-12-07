//! Estado compartido de la caja: solo atómicos (Principio I, data-model «Estado compartido»).

use super::params::{DrumParamId, DrumParams};
use super::pattern::PatternBank;
use super::track::{PatternIndex, StepIndex};
use crate::metrics::EngineMetrics;
use crate::param_store::{ParamSource, ParamStoreOf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};

/// Valor de `now_step` mientras el secuenciador está parado.
const STOPPED: u8 = u8::MAX;

/// Lo que comparten la GUI (o el plugin) y el hilo de audio.
#[derive(Debug)]
pub struct DrumShared {
    /// Parámetros.
    pub params: ParamStoreOf<DrumParamId>,
    /// Pasos de los 16 patrones.
    pub bank: PatternBank,
    /// Métricas del motor.
    pub metrics: Arc<EngineMetrics>,
    play_request: AtomicBool,
    now_step: AtomicU8,
    now_pattern: AtomicU8,
}

impl DrumShared {
    /// Estado inicial: parámetros por defecto, banco vacío y secuenciador parado.
    pub fn new(metrics: Arc<EngineMetrics>) -> Self {
        Self {
            params: ParamStoreOf::new(),
            bank: PatternBank::new(),
            metrics,
            play_request: AtomicBool::new(false),
            now_step: AtomicU8::new(STOPPED),
            now_pattern: AtomicU8::new(0),
        }
    }

    /// Pide arrancar o parar el reloj propio (se aplica al inicio del siguiente bloque).
    pub fn request_play(&self, playing: bool) {
        self.play_request.store(playing, Ordering::Relaxed);
    }

    /// Último PLAY/STOP pedido (RT).
    pub fn play_requested(&self) -> bool {
        self.play_request.load(Ordering::Relaxed)
    }

    /// Paso que suena ahora, o `None` si el secuenciador está parado.
    pub fn now_step(&self) -> Option<StepIndex> {
        StepIndex::new(usize::from(self.now_step.load(Ordering::Relaxed)))
    }

    /// Patrón que suena ahora.
    pub fn now_pattern(&self) -> PatternIndex {
        PatternIndex::new(usize::from(self.now_pattern.load(Ordering::Relaxed))).unwrap_or_default()
    }

    /// Publica la posición del secuenciador (lo llama el motor, RT).
    pub fn publish(&self, step: Option<StepIndex>, pattern: PatternIndex) {
        let step = step.map_or(STOPPED, |s| u8::try_from(s.get()).unwrap_or(STOPPED));
        self.now_step.store(step, Ordering::Relaxed);
        self.now_pattern
            .store(pattern.number().saturating_sub(1), Ordering::Relaxed);
    }
}

impl ParamSource for DrumShared {
    type Snapshot = DrumParams;

    fn snapshot(&self) -> DrumParams {
        let mut values = [0.0; DrumParamId::COUNT];
        self.params.fill_values(&mut values);
        DrumParams::from_values(values)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snapshot_reflects_the_store() {
        let shared = DrumShared::new(Arc::new(EngineMetrics::new()));
        assert_eq!(shared.snapshot(), DrumParams::default());
        shared.params.set(DrumParamId::Tempo, 98.0).unwrap();
        assert!((shared.snapshot().get(DrumParamId::Tempo) - 98.0).abs() < f32::EPSILON);
    }

    #[test]
    fn play_and_position_are_published() {
        let shared = DrumShared::new(Arc::new(EngineMetrics::new()));
        assert!(!shared.play_requested());
        assert_eq!(shared.now_step(), None);
        shared.request_play(true);
        assert!(shared.play_requested());
        let pattern = PatternIndex::new(3).unwrap();
        shared.publish(StepIndex::new(7), pattern);
        assert_eq!(shared.now_step().map(StepIndex::get), Some(7));
        assert_eq!(shared.now_pattern(), pattern);
        shared.publish(None, pattern);
        assert_eq!(shared.now_step(), None);
    }
}
