//! Estado compartido entre la GUI y el hilo de audio de la voz: solo atómicos (Principio I).

use super::params::{SingerParamId, SingerParams};
use crate::metrics::EngineMetrics;
use crate::param_store::{ParamSource, ParamStoreOf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

/// Lo que comparten la GUI y el motor de la voz.
#[derive(Debug)]
pub struct SingerShared {
    /// Parámetros.
    pub params: ParamStoreOf<SingerParamId>,
    /// Métricas del motor.
    pub metrics: Arc<EngineMetrics>,
    current_syllable: AtomicU32,
}

impl SingerShared {
    /// Estado inicial: parámetros por defecto.
    pub fn new(metrics: Arc<EngineMetrics>) -> Self {
        Self {
            params: ParamStoreOf::new(),
            metrics,
            current_syllable: AtomicU32::new(0),
        }
    }

    /// Índice de la sílaba que se canta (o la siguiente) en vivo.
    pub fn current_syllable(&self) -> u32 {
        self.current_syllable.load(Ordering::Acquire)
    }

    /// Publica el índice de la sílaba actual (lo llama el motor, RT).
    pub fn publish_syllable(&self, index: u32) {
        self.current_syllable.store(index, Ordering::Release);
    }
}

impl ParamSource for SingerShared {
    type Snapshot = SingerParams;

    fn snapshot(&self) -> SingerParams {
        let mut values = [0.0; SingerParamId::COUNT];
        self.params.fill_values(&mut values);
        SingerParams::from_values(&values)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::singer::Phone;

    #[test]
    fn snapshot_reflects_the_store() {
        let shared = SingerShared::new(Arc::new(EngineMetrics::new()));
        assert_eq!(shared.snapshot(), SingerParams::default());
        shared.params.set(SingerParamId::Vowel, 2.0).unwrap();
        assert_eq!(shared.snapshot().vowel, Phone::I);
        shared.publish_syllable(5);
        assert_eq!(shared.current_syllable(), 5);
    }
}
