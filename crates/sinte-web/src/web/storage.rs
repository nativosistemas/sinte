//! Presets de usuario en el `localStorage` del navegador (FR-1506 – FR-1508).

use sinte_preset::PresetError;
use sinte_preset::text_store::TextStore;
use std::sync::Arc;
use web_sys::Storage;

/// Mensaje de error sin detalles internos (Principio III).
const UNAVAILABLE: &str = "el almacenamiento del navegador no está disponible";
/// Mensaje si el navegador rechaza la escritura (normalmente, cuota llena).
const WRITE_REFUSED: &str = "el navegador no dejó guardar (¿almacenamiento lleno?)";

/// `localStorage` del navegador. No guarda el objeto JS (no es `Send`): lo pide en cada uso.
#[derive(Debug, Clone, Copy)]
pub struct LocalStorage;

fn storage() -> Result<Storage, PresetError> {
    web_sys::window()
        .and_then(|window| window.local_storage().ok().flatten())
        .ok_or_else(|| PresetError::Io(UNAVAILABLE.to_owned()))
}

impl TextStore for LocalStorage {
    fn keys(&self) -> Result<Vec<String>, PresetError> {
        let storage = storage()?;
        let count = storage
            .length()
            .map_err(|_| PresetError::Io(UNAVAILABLE.to_owned()))?;
        Ok((0..count)
            .filter_map(|index| storage.key(index).ok().flatten())
            .collect())
    }

    fn get(&self, key: &str) -> Result<Option<String>, PresetError> {
        storage()?
            .get_item(key)
            .map_err(|_| PresetError::Io(UNAVAILABLE.to_owned()))
    }

    fn set(&self, key: &str, text: &str) -> Result<(), PresetError> {
        storage()?
            .set_item(key, text)
            .map_err(|_| PresetError::Io(WRITE_REFUSED.to_owned()))
    }
}

/// Biblioteca de presets de usuario en `localStorage`, o `None` si el navegador no lo da
/// (modo privado estricto, almacenamiento desactivado): entonces solo hay presets de fábrica.
pub fn preset_library() -> Option<sinte_preset::PresetLibrary> {
    match storage() {
        Ok(_) => {
            tracing::info!(event = "preset_store", store = "localStorage");
            Some(sinte_preset::PresetLibrary::in_store(
                Arc::new(LocalStorage),
                crate::PRESET_KEY_PREFIX,
            ))
        }
        Err(error) => {
            tracing::warn!(event = "preset_dir_unavailable", reason = %error);
            None
        }
    }
}
