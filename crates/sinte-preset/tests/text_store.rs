//! Biblioteca de presets sobre un almacén clave → texto (spec 015, FR-1506 – FR-1508): el
//! mismo contrato que la biblioteca en disco, sin sistema de archivos (versión web).
#![allow(clippy::unwrap_used)]

use sinte_core::ParamId;
use sinte_preset::text_store::{MemoryTextStore, TextStore};
use sinte_preset::{Preset, PresetError, PresetLibrary, format::MAX_PRESET_BYTES};
use std::sync::Arc;

const PREFIX: &str = "sinte-osc/presets/";

fn library() -> (Arc<MemoryTextStore>, PresetLibrary) {
    let store = Arc::new(MemoryTextStore::default());
    let library = PresetLibrary::in_store(store.clone(), PREFIX);
    (store, library)
}

#[test]
fn save_list_load_roundtrip_in_store() {
    let (store, lib) = library();
    assert_eq!(
        lib.list(),
        Ok(Vec::new()),
        "almacén vacío ⇒ biblioteca vacía"
    );
    assert_eq!(lib.dir(), None, "no vive en un directorio");
    let mut p = Preset::defaults("zeta");
    p.set(ParamId::Cutoff, 777.0);
    lib.save(&p).unwrap();
    lib.save(&Preset::defaults("Alfa")).unwrap();
    assert_eq!(lib.list().unwrap(), ["Alfa", "zeta"]);
    assert!(lib.exists("zeta") && !lib.exists("nada"));
    assert_eq!(lib.load("zeta").unwrap().preset, p);
    p.set(ParamId::Cutoff, 999.0);
    lib.save(&p).unwrap();
    assert!((lib.load("zeta").unwrap().preset.get(ParamId::Cutoff) - 999.0).abs() < 1e-3);
    let mut keys = store.keys().unwrap();
    keys.sort();
    assert_eq!(keys, [format!("{PREFIX}Alfa"), format!("{PREFIX}zeta")]);
}

#[test]
fn listing_ignores_foreign_keys_and_bad_names() {
    let (store, lib) = library();
    store.set("otra-app/clave", "x").unwrap();
    store.set(&format!("{PREFIX}con"), "{}").unwrap();
    store.set(&format!("{PREFIX}../fuera"), "{}").unwrap();
    store.set(&format!("{PREFIX} Espacios "), "{}").unwrap();
    lib.save(&Preset::defaults("Bueno")).unwrap();
    assert_eq!(lib.list().unwrap(), ["Bueno"]);
}

#[test]
fn load_errors_in_store() {
    let (store, lib) = library();
    assert_eq!(lib.load("nada"), Err(PresetError::NotFound));
    assert!(matches!(lib.load("../x"), Err(PresetError::InvalidName(_))));
    store.set(&format!("{PREFIX}roto"), "{ no es json").unwrap();
    assert!(matches!(lib.load("roto"), Err(PresetError::Json(..))));
    let size = usize::try_from(MAX_PRESET_BYTES).unwrap() + 1;
    store
        .set(&format!("{PREFIX}enorme"), &" ".repeat(size))
        .unwrap();
    assert_eq!(lib.load("enorme"), Err(PresetError::TooLarge));
}

#[test]
fn invalid_name_is_not_saved_in_store() {
    let (store, lib) = library();
    assert!(lib.save(&Preset::defaults("../fuera")).is_err());
    assert_eq!(store.keys().unwrap(), Vec::<String>::new());
}

#[test]
fn the_key_name_wins_over_the_json_name() {
    let (store, lib) = library();
    let json = sinte_preset::to_json(&Preset::defaults("Otro"));
    store.set(&format!("{PREFIX}Bajo"), &json).unwrap();
    assert_eq!(lib.load("Bajo").unwrap().preset.name, "Bajo");
}

#[test]
fn store_errors_reach_the_caller() {
    #[derive(Debug)]
    struct Broken;
    impl TextStore for Broken {
        fn keys(&self) -> Result<Vec<String>, PresetError> {
            Err(PresetError::Io("almacén no disponible".into()))
        }
        fn get(&self, _key: &str) -> Result<Option<String>, PresetError> {
            Err(PresetError::Io("almacén no disponible".into()))
        }
        fn set(&self, _key: &str, _text: &str) -> Result<(), PresetError> {
            Err(PresetError::Io("almacén lleno".into()))
        }
    }
    let lib = PresetLibrary::in_store(Arc::new(Broken), PREFIX);
    assert!(matches!(lib.list(), Err(PresetError::Io(_))));
    assert!(matches!(lib.load("Bajo"), Err(PresetError::Io(_))));
    assert!(matches!(
        lib.save(&Preset::defaults("Bajo")),
        Err(PresetError::Io(_))
    ));
    assert!(!lib.exists("Bajo"));
}

#[test]
fn libraries_on_the_same_store_and_prefix_are_equal() {
    let store = Arc::new(MemoryTextStore::default());
    let a = PresetLibrary::in_store(store.clone(), PREFIX);
    assert_eq!(a, a.clone());
    assert_ne!(a, PresetLibrary::in_store(store, "otro/"));
    assert_ne!(a, PresetLibrary::new("/tmp/presets"));
}
