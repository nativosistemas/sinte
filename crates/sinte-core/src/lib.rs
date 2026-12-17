//! # sinte-core
//!
//! Motor DSP puro del sintetizador Sinte: sin E/S, sin dependencias de audio ni GUI,
//! determinista y testeable offline. Ver `specs/001-single-oscillator-synth/`.
//!
//! Reglas (Constitución): las funciones alcanzables desde [`Engine::next_frame`] no reservan
//! memoria, no toman locks, no registran logs y no tienen caminos de panic.
#![forbid(unsafe_code)]

pub mod chorus;
pub mod constants;
pub mod delay;
pub mod drums;
pub mod effects;
pub mod engine;
pub mod envelope;
pub mod events;
pub mod filter;
pub mod frame;
pub mod instrument;
pub mod lfo;
pub mod metrics;
pub mod midi;
pub mod noise;
pub mod note_stack;
pub mod oscillator;
pub mod param_store;
pub mod params;
pub mod phase;
pub mod pitch;
pub mod polyblep;
pub mod reverb;
pub mod sampler;
pub mod shaper;
pub mod singer;
pub mod smoother;
pub mod string;
pub mod studio;
pub mod voice;
pub mod voice_alloc;
pub mod waveform;

pub use engine::Engine;
pub use events::{EventConsumer, EventProducer, Note, NoteEvent, NoteSink, QueueFull, event_queue};
pub use frame::{SampleRate, SampleRateError, StereoFrame};
pub use instrument::Instrument;
pub use metrics::{EngineMetrics, MetricsSnapshot, StreamErrorKind, StreamState};
pub use midi::parse_midi;
pub use param_store::{ParamSource, ParamStore, ParamStoreOf};
pub use params::{
    ChorusMode, EffectsParams, FilterParams, FilterType, LfoParams, LfoWave, OscillatorParams,
    ParamError, ParamId, ParamKind, ParamSpec, ParamSpecOf, ParamTable, Taper, Unit, VoiceMode,
    Waveform,
};
pub use waveform::Shape;
