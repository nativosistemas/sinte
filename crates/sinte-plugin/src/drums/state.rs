//! Estado de «Sinte Drums» en el proyecto del DAW (FR-942, `contracts/preset-format.md`):
//! `{"kit": <kit sinte-drums-kit>, "seq": 0|1}`, con el mismo límite de 64 KiB.

use serde_json::Value;
use sinte_core::drums::{DrumParamId, DrumShared};
use sinte_preset::PresetError;
use sinte_preset::drums::{DrumKit, kit_from_json, kit_to_json};
use sinte_preset::format::MAX_PRESET_BYTES;
use std::io::Read;
use thiserror::Error;

/// Nombre del kit que envuelve el estado.
const STATE_NAME: &str = "DAW state";

/// Error al leer el estado que entrega el anfitrión.
#[derive(Debug, Error)]
pub enum DrumStateError {
    /// El anfitrión no pudo entregar los datos.
    #[error("no se pudo leer el estado del anfitrión")]
    Read(#[from] std::io::Error),
    /// Demasiado grande, no es texto o no tiene la forma esperada.
    #[error("estado no válido")]
    Invalid,
    /// El kit no es válido.
    #[error("estado no válido: {0}")]
    Kit(#[from] PresetError),
}

/// Serializa el panel (kit + SEQ).
pub fn encode(shared: &DrumShared) -> Vec<u8> {
    let kit = DrumKit::from_shared(STATE_NAME, shared);
    let kit: Value = serde_json::from_str(&kit_to_json(&kit)).unwrap_or(Value::Null);
    let seq = u8::from(shared.params.get(DrumParamId::Seq) >= 0.5);
    let state = serde_json::json!({ "kit": kit, "seq": seq });
    state.to_string().into_bytes()
}

/// Lee un estado de `input` (como mucho 64 KiB) y lo aplica a `shared`. Si no es válido,
/// `shared` no cambia.
///
/// # Errors
/// [`DrumStateError`] si la lectura falla o el estado no es válido.
pub fn decode_into(input: &mut impl Read, shared: &DrumShared) -> Result<(), DrumStateError> {
    let mut bytes = Vec::new();
    input
        .take(MAX_PRESET_BYTES.saturating_add(1))
        .read_to_end(&mut bytes)?;
    if u64::try_from(bytes.len()).unwrap_or(u64::MAX) > MAX_PRESET_BYTES {
        return Err(DrumStateError::Invalid);
    }
    let root: Value = serde_json::from_slice(&bytes).map_err(|_| DrumStateError::Invalid)?;
    let seq = match root.get("seq").and_then(Value::as_u64) {
        Some(0) => 0.0,
        Some(1) => 1.0,
        _ => return Err(DrumStateError::Invalid),
    };
    let kit = root.get("kit").ok_or(DrumStateError::Invalid)?;
    let kit = kit_from_json(&kit.to_string())?.preset;
    kit.apply(shared);
    // 0 / 1 siempre válidos.
    let _ = shared.params.set(DrumParamId::Seq, seq);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use sinte_core::EngineMetrics;
    use sinte_core::drums::{PatternIndex, Step, StepIndex, Track};
    use std::sync::Arc;

    fn shared() -> DrumShared {
        DrumShared::new(Arc::new(EngineMetrics::new()))
    }

    #[test]
    fn state_round_trips_kit_patterns_and_seq() {
        let saved = shared();
        saved.params.set(DrumParamId::Tempo, 93.0).unwrap();
        saved.params.set(DrumParamId::Seq, 1.0).unwrap();
        let p = PatternIndex::new(7).unwrap();
        saved
            .bank
            .set_step(p, Track::Clap, StepIndex::new(9).unwrap(), Step::Accent);
        let loaded = shared();
        decode_into(&mut encode(&saved).as_slice(), &loaded).unwrap();
        assert!((loaded.params.get(DrumParamId::Tempo) - 93.0).abs() < 1e-6);
        assert!((loaded.params.get(DrumParamId::Seq) - 1.0).abs() < 1e-6);
        assert_eq!(loaded.bank.pattern(p), saved.bank.pattern(p));
    }

    #[test]
    fn invalid_states_change_nothing() {
        let target = shared();
        target.params.set(DrumParamId::Tempo, 111.0).unwrap();
        let sinte = br#"{"format":"sinte-preset","version":1,"params":{}}"#.to_vec();
        let no_seq =
            br#"{"kit":{"format":"sinte-drums-kit","version":1,"params":{"tempo":90}}}"#.to_vec();
        let bad_kit =
            br#"{"kit":{"format":"sinte-preset","version":1,"params":{}},"seq":0}"#.to_vec();
        let huge = vec![b' '; 70_000];
        for state in [sinte, no_seq, bad_kit, huge, b"\xff".to_vec()] {
            assert!(decode_into(&mut state.as_slice(), &target).is_err());
            assert!((target.params.get(DrumParamId::Tempo) - 111.0).abs() < 1e-6);
        }
    }
}
