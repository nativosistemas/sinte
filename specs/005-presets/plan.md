# Implementation Plan: Presets (005)

## Summary

Nuevo crate `sinte-preset` (capa entre `sinte-core` y `sinte-gui`/`sinte-app`): formato JSON, presets de fábrica y
biblioteca en disco. `sinte-core` solo gana `ParamId::key()` (pura, sin dependencias nuevas).

```text
sinte-core ← sinte-preset ← sinte-gui, sinte-app
```

## Decisiones de bajo nivel fijadas

| Tema | Decisión |
|------|----------|
| Crate | `sinte-preset`: `format` (JSON ↔ valores), `factory`, `library` (E/S). Nunca se usa desde el hilo de audio. |
| JSON | `serde_json::Value` construido/leído a mano: sin `serde` derive (sin dependencias nuevas). |
| Valores | `[f32; ParamId::COUNT]` saneados con `ParamSpec::sanitize`; se aplican vía `ParamStore::set`. |
| Directorio | Variables de entorno de cada plataforma, sin crate `dirs` (YAGNI). |
| Escritura | `<nombre>.json.tmp` + `fs::rename`. |
| GUI | `preset_bar.rs` con widgets nativos de egui (ComboBox, TextEdit) colocados con `UiBuilder::max_rect`. |

## Research

- `serde_json` ya está en `Cargo.lock` y en la lista blanca de `cargo-deny` (dev-dependency de `sinte-app`); pasa a
  dependencia normal de `sinte-preset`. No se añade ninguna dependencia nueva al workspace.
