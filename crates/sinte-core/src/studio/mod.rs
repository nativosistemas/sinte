//! Estudio «Sinte Studio» (spec 010): pistas de Sinte y Sinte Drums, mezcla, transporte en
//! divisiones de negra, arreglo de clips, grabación de notas y metrónomo. Mismas reglas de tiempo
//! real que los instrumentos (Principio I): todo lo alcanzable desde [`StudioEngine::render`] es RT.

pub mod arrangement;
pub mod automation;
pub mod engine;
pub mod history;
pub mod metronome;
pub mod params;
pub mod recorder;
pub mod shared;
pub mod song;
pub mod take;
pub mod time;
pub mod transport;

pub use arrangement::{Arrangement, ArrangementError, Clip, ClipNote, TrackIndex};
pub use automation::{AutoPoint, AutoTarget, Lane};
pub use engine::StudioEngine;
pub use history::History;
pub use params::{StudioParamId, StudioParams, StudioSpec};
pub use recorder::{RecorderConsumer, RecorderMessage, RecorderProducer, recorder_channel};
pub use shared::{StudioShared, TrackKind, TrackSlotShared};
pub use song::{Song, SongEvent, SongReceiver, SongSender, clip_syllables, compile, song_channel};
pub use take::Take;
pub use time::Position;
