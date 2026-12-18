# Implementation Plan: Sinte Voz en el navegador

**Branch**: `024-web-voz` | **Spec**: [spec.md](spec.md)

## Summary

Un binario web más, calcado de Sinte Sampler en el navegador (spec 017): `web/voz.rs` crea
`SingerShared`, abre el audio con `start_output_requested` y la fábrica del motor crea el `Singer`
y su `lyric_link()`; el `LyricSender` vuelve por una referencia `&mut` porque la fábrica se llama
dentro de `start_output_requested` (no hay hilos en el navegador). El panel es `SingerApp` de
`sinte-gui` sin cambios.

## Technical Context

Rust 1.99.1, `wasm32-unknown-unknown`, `wasm-bindgen` fijado en `Cargo.lock`, eframe/egui, Web Audio
vía `sinte-audio` (feature `web`). Sin dependencias nuevas.

## Constitution Check

- Sin `unsafe`; dependencias de navegador solo en el bloque `cfg(target_arch = "wasm32")`.
- El motor no cambia: las reglas del callback de audio siguen las de la spec 022.
- GUI (Principio IX): no hay controles nuevos.
- Cambia la lista de binarios web de `CLAUDE.md`: esta spec es la que lo autoriza.

## Decisiones

- **Letra inicial** «can-ta y no llo-res», para que el primer toque ya cante (en escritorio está vacía
  porque se pasa con `--lyric`).
- **Icono**: el de escritorio, `sinte-voz-256.png`.
- **Estudio web**: la misma técnica para entregar las colas de letra (`lyric_senders`).

## Archivos

`crates/sinte-web/src/bin/sinte-voz-web.rs`, `crates/sinte-web/src/web/{voz.rs,mod.rs,studio.rs}`,
`crates/sinte-web/{Cargo.toml,src/lib.rs}`, `web/{voz.html,index.html}`, `scripts/build-web.sh`,
`.github/workflows/{ci.yml,pages.yml}`, `Makefile`, `CLAUDE.md`, `README.md`.
