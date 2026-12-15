//! Almacén clave → texto para la biblioteca de presets cuando no hay sistema de archivos
//! (spec 015: la versión web guarda los presets en el `localStorage` del navegador).
//!
//! El almacén solo guarda texto; la validación de nombres, el límite de tamaño y el formato
//! siguen en [`crate::library`], igual que con los archivos.

use crate::PresetError;
use std::collections::BTreeMap;
use std::sync::Mutex;

/// Almacén de textos por clave. Solo para hilos no-RT.
pub trait TextStore: Send + Sync + std::fmt::Debug {
    /// Todas las claves del almacén (en cualquier orden).
    ///
    /// # Errors
    /// [`PresetError::Io`] si el almacén no se puede leer.
    fn keys(&self) -> Result<Vec<String>, PresetError>;

    /// Texto guardado en `key`, o `None` si no existe.
    ///
    /// # Errors
    /// [`PresetError::Io`] si el almacén no se puede leer.
    fn get(&self, key: &str) -> Result<Option<String>, PresetError>;

    /// Guarda `text` en `key` (sobrescribe).
    ///
    /// # Errors
    /// [`PresetError::Io`] si el almacén no se puede escribir (por ejemplo, está lleno).
    fn set(&self, key: &str, text: &str) -> Result<(), PresetError>;
}

/// Almacén en memoria: para pruebas y como reserva cuando el navegador no da almacenamiento.
#[derive(Debug, Default)]
pub struct MemoryTextStore {
    entries: Mutex<BTreeMap<String, String>>,
}

impl MemoryTextStore {
    fn entries(&self) -> std::sync::MutexGuard<'_, BTreeMap<String, String>> {
        // Un pánico con el lock tomado no deja datos a medias: el mapa sigue siendo válido.
        self.entries
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

impl TextStore for MemoryTextStore {
    fn keys(&self) -> Result<Vec<String>, PresetError> {
        Ok(self.entries().keys().cloned().collect())
    }

    fn get(&self, key: &str) -> Result<Option<String>, PresetError> {
        Ok(self.entries().get(key).cloned())
    }

    fn set(&self, key: &str, text: &str) -> Result<(), PresetError> {
        self.entries().insert(key.to_owned(), text.to_owned());
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memory_store_roundtrip() {
        let store = MemoryTextStore::default();
        assert_eq!(store.get("a"), Ok(None));
        store.set("a", "uno").unwrap_or_default();
        store.set("a", "dos").unwrap_or_default();
        store.set("b", "tres").unwrap_or_default();
        assert_eq!(store.get("a"), Ok(Some("dos".to_owned())));
        assert_eq!(store.keys(), Ok(vec!["a".to_owned(), "b".to_owned()]));
    }
}
