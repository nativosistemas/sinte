//! Sinte Sampler (spec 014): instrumento que reproduce un sample WAV en memoria.
//!
//! Dominio puro: sin E/S ni audio. El buffer llega ya decodificado desde `sinte-preset` y se
//! intercambia con el hilo de audio por colas `rtrb` (research R4).

pub mod buffer;
pub mod engine;
pub mod params;
pub mod region;
pub mod shared;
pub mod swap;
pub mod voice;

pub use buffer::{Channels, SampleBuffer, SampleError, SampleErrorKind};
pub use engine::Sampler;
pub use params::{AmpParams, PlayMode, PlaybackParams, SamplerParamId, SamplerParams};
pub use shared::SamplerShared;
pub use swap::{SampleLink, SampleSwap};
