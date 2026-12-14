//! Plugin «Sinte Sampler» (spec 014): el sampler dentro del DAW, en el mismo binario que
//! «Sinte» y «Sinte Drums» ([`crate::entry`]).

pub mod extensions;
pub mod params;
pub mod plugin;
pub mod state;

pub use plugin::{SAMPLER_PLUGIN_ID, SAMPLER_PLUGIN_NAME, SamplerPlugin};
