//! Parte del navegador (solo `wasm32`): arranque tras el clic del usuario, audio, MIDI,
//! presets en `localStorage` y consola. Cada programa tiene su módulo con su `main`.

mod app;
mod console;
pub mod drums;
mod midi;
pub mod osc;
mod start;
mod storage;
