//! Parte del navegador (solo `wasm32`): arranque tras el clic del usuario, audio, MIDI,
//! presets en `localStorage` y consola.

mod app;
mod console;
mod midi;
mod start;
mod storage;

pub use start::main;
