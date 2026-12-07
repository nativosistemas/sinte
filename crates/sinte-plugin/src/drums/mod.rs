//! Plugin «Sinte Drums» (spec 009): la caja de ritmos dentro del DAW, en el mismo binario que
//! «Sinte» ([`crate::entry`]).

pub mod extensions;
pub mod params;
pub mod plugin;
pub mod state;
pub mod transport;

pub use plugin::{DRUMS_PLUGIN_ID, DRUMS_PLUGIN_NAME, DrumsPlugin};
