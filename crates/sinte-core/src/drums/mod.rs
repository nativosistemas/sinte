//! Caja de ritmos sintetizada «Sinte Drums» (spec 009): 8 percusiones, secuenciador de 16
//! pasos exacto a la muestra y estado compartido sin locks. Mismas reglas de tiempo real que
//! el motor de Sinte (Principio I).

pub mod machine;
pub mod params;
pub mod pattern;
pub mod sequencer;
pub mod shared;
pub mod track;
pub mod voices;

pub use machine::{DrumMachine, velocity_gain};
pub use params::{DrumParamId, DrumParams, DrumSpec};
pub use pattern::{PatternBank, PatternRows};
pub use sequencer::HostTransport;
pub use shared::DrumShared;
pub use track::{PatternIndex, Step, StepIndex, Track, Velocity, pattern_for_note};
