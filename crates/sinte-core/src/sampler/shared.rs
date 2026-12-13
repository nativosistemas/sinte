//! Estado compartido entre la GUI (o el plugin) y el hilo de audio del sampler: solo atómicos
//! (Principio I). El buffer del sample no pasa por aquí: viaja por las colas de `swap`.

use super::params::{SamplerParamId, SamplerParams};
use crate::metrics::EngineMetrics;
use crate::param_store::{ParamSource, ParamStoreOf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

/// Lo que comparten la GUI y el motor del sampler.
#[derive(Debug)]
pub struct SamplerShared {
    /// Parámetros.
    pub params: ParamStoreOf<SamplerParamId>,
    /// Métricas del motor.
    pub metrics: Arc<EngineMetrics>,
    active_sample_id: AtomicU64,
}

impl SamplerShared {
    /// Estado inicial: parámetros por defecto y sin sample.
    pub fn new(metrics: Arc<EngineMetrics>) -> Self {
        Self {
            params: ParamStoreOf::new(),
            metrics,
            active_sample_id: AtomicU64::new(0),
        }
    }

    /// Id de la carga que suena ahora (0 = sin sample).
    pub fn active_sample_id(&self) -> u64 {
        self.active_sample_id.load(Ordering::Acquire)
    }

    /// Publica el id del sample que suena (lo llama el motor, RT).
    pub fn publish_sample_id(&self, id: u64) {
        self.active_sample_id.store(id, Ordering::Release);
    }
}

impl ParamSource for SamplerShared {
    type Snapshot = SamplerParams;

    fn snapshot(&self) -> SamplerParams {
        let mut values = [0.0; SamplerParamId::COUNT];
        self.params.fill_values(&mut values);
        SamplerParams::from_values(&values)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sampler::params::PlayMode;

    #[test]
    fn snapshot_reflects_the_store() {
        let shared = SamplerShared::new(Arc::new(EngineMetrics::new()));
        assert_eq!(shared.snapshot(), SamplerParams::default());
        shared.params.set(SamplerParamId::Mode, 1.0).unwrap();
        shared.params.set(SamplerParamId::Root, 48.0).unwrap();
        let snapshot = shared.snapshot();
        assert_eq!(snapshot.playback.mode, PlayMode::Loop);
        assert_eq!(snapshot.playback.root.value(), 48);
    }

    #[test]
    fn sample_id_is_published() {
        let shared = SamplerShared::new(Arc::new(EngineMetrics::new()));
        assert_eq!(shared.active_sample_id(), 0);
        shared.publish_sample_id(7);
        assert_eq!(shared.active_sample_id(), 7);
    }
}
