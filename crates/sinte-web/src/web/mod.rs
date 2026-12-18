//! Parte del navegador (solo `wasm32`): arranque tras el clic del usuario, audio, MIDI,
//! presets en `localStorage` y consola. Cada programa tiene su módulo con su `main`.

mod app;
mod console;
pub mod drums;
mod files;
mod midi;
pub mod osc;
pub mod sampler;
mod start;
mod storage;
pub mod studio;
pub mod voz;
