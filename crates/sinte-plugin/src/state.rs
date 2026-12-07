//! Estado del plugin dentro del proyecto del DAW: el mismo JSON validado de los presets
//! (spec 005). Un proyecto guardado se puede leer a mano y sobrevive a parámetros nuevos.

use sinte_core::ParamStore;
use sinte_preset::format::{MAX_PRESET_BYTES, from_json, to_json};
use sinte_preset::{Preset, PresetError};
use std::io::Read;
use thiserror::Error;

/// Nombre del preset que envuelve el estado.
const STATE_NAME: &str = "DAW state";

/// Error al leer el estado que entrega el anfitrión.
#[derive(Debug, Error)]
pub enum StateError {
    /// El anfitrión no pudo entregar los datos.
    #[error("no se pudo leer el estado del anfitrión")]
    Read(#[from] std::io::Error),
    /// Los datos no son texto UTF-8.
    #[error("el estado no es texto UTF-8")]
    NotText,
    /// Los datos no son un estado de Sinte válido.
    #[error("estado no válido: {0}")]
    Preset(#[from] PresetError),
}

/// Serializa los parámetros actuales.
pub fn encode(store: &ParamStore) -> Vec<u8> {
    to_json(&Preset::from_store(STATE_NAME, store)).into_bytes()
}

/// Lee un estado de `input` (como mucho [`MAX_PRESET_BYTES`]) y lo aplica a `store`. Si el
/// estado no es válido, `store` no cambia.
///
/// # Errors
/// [`StateError`] si la lectura falla o los datos no son un estado válido.
pub fn decode_into(input: &mut impl Read, store: &ParamStore) -> Result<(), StateError> {
    let mut bytes = Vec::new();
    // Un byte más que el límite: así un estado demasiado grande se detecta y se rechaza.
    input
        .take(MAX_PRESET_BYTES.saturating_add(1))
        .read_to_end(&mut bytes)?;
    let text = std::str::from_utf8(&bytes).map_err(|_| StateError::NotText)?;
    from_json(text)?.preset.apply(store);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use sinte_core::ParamId;

    #[test]
    fn state_round_trips_every_parameter() {
        let saved = ParamStore::new();
        for id in ParamId::ALL {
            let spec = id.spec();
            saved
                .set(id, spec.min + (spec.max - spec.min) * 0.3)
                .unwrap();
        }
        let bytes = encode(&saved);
        let loaded = ParamStore::new();
        decode_into(&mut bytes.as_slice(), &loaded).unwrap();
        assert_eq!(loaded.values(), saved.values());
    }

    #[test]
    fn invalid_state_is_rejected_and_changes_nothing() {
        let store = ParamStore::new();
        store.set(ParamId::Cutoff, 432.0).unwrap();
        let before = store.values();
        for bad in [&b"no es json"[..], &[0xFF, 0xFE, 0x00][..], b"{}", b""] {
            assert!(decode_into(&mut &*bad, &store).is_err());
            assert_eq!(store.values(), before);
        }
    }

    #[test]
    fn oversized_state_is_rejected_without_reading_it_all() {
        let store = ParamStore::new();
        let mut endless = std::io::repeat(b' ');
        assert!(matches!(
            decode_into(&mut endless, &store),
            Err(StateError::Preset(PresetError::TooLarge))
        ));
    }

    #[test]
    fn out_of_range_values_are_clamped() {
        let store = ParamStore::new();
        let text = String::from_utf8(encode(&store))
            .unwrap()
            .replace("\"pan\": 0", "\"pan\": 99");
        decode_into(&mut text.as_bytes(), &store).unwrap();
        assert_eq!(store.get(ParamId::Pan), 1.0);
    }
}
