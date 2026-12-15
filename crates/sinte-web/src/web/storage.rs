//! Presets de usuario en el `localStorage` del navegador (FR-1506 – FR-1508; kits de Sinte
//! Drums en la spec 016, proyectos de Sinte Studio en la 018).

use sinte_preset::text_store::TextStore;
use sinte_preset::{PresetError, PresetFormat, PresetLibraryOf};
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

/// `localStorage` como almacén de texto para las claves que empiezan por `prefix`, o `None` si
/// el navegador no da almacenamiento (modo privado estricto, almacenamiento desactivado).
pub fn store(prefix: &str) -> Option<Arc<dyn TextStore>> {
    match storage() {
        Ok(_) => {
            tracing::info!(event = "preset_store", store = "localStorage", prefix);
            Some(Arc::new(LocalStorage))
        }
        Err(error) => {
            tracing::warn!(event = "preset_dir_unavailable", reason = %error);
            None
        }
    }
}

/// Biblioteca de presets de usuario en `localStorage`, con las claves `prefix` + nombre, o
/// `None` si no hay almacenamiento: entonces solo hay presets de fábrica.
pub fn library<F: PresetFormat>(prefix: &str) -> Option<PresetLibraryOf<F>> {
    store(prefix).map(|store| PresetLibraryOf::in_store(store, prefix))
}
