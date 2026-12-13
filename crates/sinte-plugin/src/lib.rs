//! # sinte-plugin
//!
//! Sinte como plugin de instrumento **CLAP** y **VST3** (spec 008): el DAW pone las
//! pistas, la secuenciación, la automatización y la mezcla; Sinte pone el sonido y su panel.
//!
//! Es una segunda raíz de composición (la primera es `sinte-app`): conecta el motor de
//! `sinte-core`, los presets de `sinte-preset` y el panel de `sinte-gui` con el anfitrión.
//!
//! - [`params`]: los parámetros tal como los ve el DAW (puro).
//! - [`sync`]: avisa al DAW de lo que se mueve en el panel (atómicos, RT-safe).
//! - [`synth`]: motor + búfer de bloque para canales separados (puro, RT-safe).
//! - [`state`]: estado guardado en el proyecto del DAW (formato de preset).
//! - [`plugin`]: ciclo de vida y proceso de audio CLAP (con `clack`).
//! - [`extensions`]: puertos, parámetros y estado ante el anfitrión.
//! - [`editor`]: el panel incrustado en la ventana del DAW (común a los dos instrumentos).
//! - [`entry`]: la fábrica con «Sinte», «Sinte Drums» y «Sinte Sampler».
//! - [`drums`]: el plugin de la caja de ritmos.
//! - [`sampler`]: el plugin del sampler (spec 014).
//!
//! El formato VST3 lo aporta `clap-wrapper`, que envuelve el mismo plugin CLAP.
//!
//! `unsafe`: este crate no escribe ningún bloque `unsafe`. Las dos macros de exportación
//! (`clack_export_entry!` y `clap_wrapper::export_vst3!`) generan los símbolos C que busca
//! el DAW; es la excepción acotada del Principio III de la constitución (v1.2.0).

pub mod drums;
pub mod editor;
pub mod entry;
pub mod extensions;
pub mod params;
pub mod plugin;
pub mod sampler;
pub mod state;
pub mod sync;
pub mod synth;

pub use drums::{DRUMS_PLUGIN_ID, DRUMS_PLUGIN_NAME, DrumsPlugin};
pub use plugin::{PLUGIN_ID, PLUGIN_NAME, SintePlugin};
pub use sampler::{SAMPLER_PLUGIN_ID, SAMPLER_PLUGIN_NAME, SamplerPlugin};

clack_plugin::clack_export_entry!(entry::SinteEntry);

#[cfg(feature = "vst3")]
clap_wrapper::export_vst3!();
