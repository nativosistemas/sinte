//! Bancos ya cargados en este proceso (spec 023). Guarda referencias débiles: un banco se
//! reutiliza mientras alguien lo tenga (el panel, el estudio, la CLI antes del render) y se
//! libera con el último `Arc`. Así el render de la CLI no vuelve a leer un banco de 100 MB que
//! ya validó, y el panel y el estudio comparten el mismo banco.

use super::load::{BankError, LoadedBank, load_bank};
use sinte_core::singer::{AliasScheme, VoiceBank};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock, Weak};

type Key = (PathBuf, Option<&'static str>);
type Entry = (Weak<VoiceBank>, super::load::BankReport);

fn cache() -> &'static Mutex<HashMap<Key, Entry>> {
    static CACHE: OnceLock<Mutex<HashMap<Key, Entry>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Como [`load_bank`], pero devuelve el banco ya cargado si sigue vivo. No-RT.
///
/// # Errors
/// [`BankError`].
pub fn load_bank_shared(
    dir: &Path,
    scheme: Option<AliasScheme>,
    origin: &'static str,
) -> Result<LoadedBank, BankError> {
    let canonical = std::fs::canonicalize(dir).map_err(|_| BankError::NotFound)?;
    let key = (canonical, scheme.map(AliasScheme::key));
    if let Ok(mut map) = cache().lock() {
        map.retain(|_, (bank, _)| bank.strong_count() > 0);
        if let Some((bank, report)) = map.get(&key)
            && let Some(bank) = bank.upgrade()
        {
            return Ok(LoadedBank {
                bank,
                report: report.clone(),
            });
        }
    }
    let loaded = load_bank(&key.0, scheme, origin)?;
    if let Ok(mut map) = cache().lock() {
        map.insert(
            key,
            (
                std::sync::Arc::downgrade(&loaded.bank),
                loaded.report.clone(),
            ),
        );
    }
    Ok(loaded)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::singer::bank::write_synthetic_bank;
    use std::sync::Arc;

    #[test]
    fn reuses_a_live_bank_and_forgets_a_dropped_one() {
        let dir = tempfile::tempdir().unwrap();
        write_synthetic_bank(dir.path()).unwrap();
        let a = load_bank_shared(dir.path(), None, "test").unwrap();
        let b = load_bank_shared(dir.path(), None, "test").unwrap();
        assert!(Arc::ptr_eq(&a.bank, &b.bank));
        let weak = Arc::downgrade(&a.bank);
        drop((a, b));
        assert!(weak.upgrade().is_none());
        let c = load_bank_shared(dir.path(), Some(AliasScheme::Cv), "test").unwrap();
        assert_eq!(c.report.scheme, Some(AliasScheme::Cv));
        assert!(matches!(
            load_bank_shared(&dir.path().join("no"), None, "test"),
            Err(BankError::NotFound)
        ));
    }
}
