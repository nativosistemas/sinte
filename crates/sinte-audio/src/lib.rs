//! # sinte-audio
//!
//! Conecta el motor de `sinte-core` con el mundo exterior respetando las reglas de tiempo real:
//! - [`processor`]: procesador independiente del dispositivo (testeable sin hardware).
//! - [`cpal_backend`]: stream de salida con `cpal`.
//! - [`midi`]: entrada MIDI con `midir`.
//! - [`monitor`]: hilo no-RT que registra las métricas del motor.
#![forbid(unsafe_code)]

pub mod channel_map;
pub mod cpal_backend;
pub mod error;
pub mod midi;
pub mod monitor;
pub mod processor;

pub use cpal_backend::{
    AudioOutput, OutputInfo, StreamRequest, list_output_devices, start_output,
    start_output_requested, start_output_with,
};
pub use error::{AudioError, MidiError};
pub use midi::{MidiConnection, connect_midi, list_midi_ports};
pub use monitor::{MonitorHandle, spawn_monitor};
pub use processor::{AudioProcessor, PROCESS_BLOCK_FRAMES};
pub use sinte_core::parse_midi;
