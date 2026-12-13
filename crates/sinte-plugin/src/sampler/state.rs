//! Estado de «Sinte Sampler» en el proyecto del DAW (`contracts/preset-format.md`, «Estado del
//! plugin»): el preset actual tal cual, con la **ruta** del sample (nunca el audio) y el mismo
//! límite de 64 KiB.

use sinte_core::sampler::SamplerShared;
use sinte_preset::PresetError;
use sinte_preset::format::MAX_PRESET_BYTES;
use sinte_preset::sampler::loader::{LoadOrigin, SampleLoader};
use sinte_preset::sampler::{SamplerPreset, sampler_from_json, sampler_to_json};
use std::io::Read;
use thiserror::Error;

/// Nombre del preset que envuelve el estado.
const STATE_NAME: &str = "DAW state";

/// Error al leer el estado que entrega el anfitrión.
#[derive(Debug, Error)]
pub enum SamplerStateError {
    /// El anfitrión no pudo entregar los datos.
    #[error("no se pudo leer el estado del anfitrión")]
    Read(#[from] std::io::Error),
    /// Demasiado grande o no es texto.
    #[error("estado no válido")]
    Invalid,
    /// El preset no es válido.
    #[error("estado no válido: {0}")]
    Preset(#[from] PresetError),
}

/// Serializa el sonido actual: parámetros y referencia del sample.
pub fn encode(shared: &SamplerShared, loader: &SampleLoader) -> Vec<u8> {
    let preset = SamplerPreset::from_store(STATE_NAME, &shared.params, loader.source());
    sampler_to_json(&preset).into_bytes()
}

/// Lee un estado de `input` (como mucho 64 KiB) y lo aplica: parámetros y `load_now` del
/// sample (en el hilo que llama). Si el estado no es válido, nada cambia; si solo falla el
/// sample, los parámetros quedan aplicados y el cargador en `Missing`/`Failed` (FR-1463).
///
/// # Errors
/// [`SamplerStateError`] si la lectura falla o el estado no es válido.
pub fn decode_into(
    input: &mut impl Read,
    shared: &SamplerShared,
    loader: &SampleLoader,
) -> Result<(), SamplerStateError> {
    let mut bytes = Vec::new();
    input
        .take(MAX_PRESET_BYTES.saturating_add(1))
        .read_to_end(&mut bytes)?;
    if u64::try_from(bytes.len()).unwrap_or(u64::MAX) > MAX_PRESET_BYTES {
        return Err(SamplerStateError::Invalid);
    }
    let text = std::str::from_utf8(&bytes).map_err(|_| SamplerStateError::Invalid)?;
    let preset = sampler_from_json(text)?.preset;
    // El fallo del sample ya queda en `loader.status()` (y en el log `sample_missing`).
    let _ = loader.apply_preset_now(&preset, &shared.params, LoadOrigin::State);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use sinte_core::EngineMetrics;
    use sinte_core::sampler::SamplerParamId;
    use sinte_preset::sampler::FactorySample;
    use sinte_preset::sampler::loader::{SampleRef, SampleStatus};
    use std::sync::Arc;

    fn shared() -> SamplerShared {
        SamplerShared::new(Arc::new(EngineMetrics::new()))
    }

    #[test]
    fn state_round_trips_params_and_sample_reference() {
        let (saved, saved_loader) = (shared(), SampleLoader::detached());
        let pad = sinte_preset::sampler::sampler_factory("Warm Pad").unwrap();
        saved_loader
            .apply_preset_now(&pad, &saved.params, LoadOrigin::Preset)
            .unwrap();
        saved.params.set(SamplerParamId::Cutoff, 1_234.0).unwrap();
        let (target, loader) = (shared(), SampleLoader::detached());
        decode_into(
            &mut encode(&saved, &saved_loader).as_slice(),
            &target,
            &loader,
        )
        .unwrap();
        assert!((target.params.get(SamplerParamId::Cutoff) - 1_234.0).abs() < 1e-3);
        assert_eq!(loader.source(), SampleRef::Factory(FactorySample::Pad));
        assert!(matches!(loader.status(), SampleStatus::Ready(_)));
    }

    #[test]
    fn invalid_states_change_nothing() {
        let (target, loader) = (shared(), SampleLoader::detached());
        target.params.set(SamplerParamId::Cutoff, 999.0).unwrap();
        let sinte = br#"{"format":"sinte-preset","version":1,"params":{}}"#.to_vec();
        let drums = br#"{"format":"sinte-drums-kit","version":1,"params":{}}"#.to_vec();
        let bad_sample =
            br#"{"format":"sinte-sampler-preset","version":1,"params":{},"sample":{"path":"a.wav"}}"#
                .to_vec();
        let huge = vec![b' '; 70_000];
        for state in [sinte, drums, bad_sample, huge, b"\xff".to_vec()] {
            assert!(decode_into(&mut state.as_slice(), &target, &loader).is_err());
            assert!((target.params.get(SamplerParamId::Cutoff) - 999.0).abs() < 1e-3);
            assert_eq!(loader.status(), SampleStatus::Empty);
        }
    }
}
