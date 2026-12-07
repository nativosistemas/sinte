# Contrato: API de `sinte_core::studio`

```rust
pub mod time {        // TICKS_PER_BEAT, TICKS_PER_BAR, MAX_TICKS
    pub fn bar_floor(tick: u64) -> u64; pub fn bar_ceil(tick: u64) -> u64; pub fn beat_round(tick: u64) -> u64;
    pub fn ticks_at(frames: u64, frames_per_tick: f64) -> u64;   // cast auditado
    pub fn frames_per_tick(bpm: f32, sr: SampleRate) -> f64;
    pub struct Position { pub bar: u32, pub beat: u8 }          // Position::of(tick)
}
pub struct StudioParamId; impl ParamTable for StudioParamId;    // 35 parámetros, ver data-model
pub struct StudioParams;                                        // instantánea (Copy)
pub struct TrackIndex(u8);  pub enum TrackKind { Sinte, Drums }
pub struct Clip; pub struct ClipNote; pub struct Arrangement;  pub enum ArrangementError
pub struct Take;                                                // Take::new(track, tick).push(..).finish(tick)
pub struct History<T: Clone>;                                   // push, undo, redo, can_undo, can_redo
pub struct Song; pub fn compile(&Arrangement) -> Song;
pub fn song_channel() -> (SongSender, SongReceiver);            // SongSender::send(Song) / collect()
pub fn recorder_channel() -> (RecorderProducer, RecorderConsumer);
pub enum RecorderMessage { Started{..}, Note{..}, Stopped{..} }
pub struct StudioShared;                                        // ver data-model
pub struct StudioEngine;                                        // impl Instrument<Params = StudioParams>
impl StudioEngine {
    pub fn new(sr: SampleRate, seed: u64, shared: Arc<StudioShared>, songs: SongReceiver,
               recorder: Option<RecorderProducer>) -> Self;     // reserva todo aquí
    pub fn set_params_immediate(&mut self, p: &StudioParams);
    pub fn set_metronome_enabled(&mut self, live: bool);        // render: false
}
```

Contrato de `StudioEngine` (tests `studio_timing.rs`, `studio_properties.rs`, `instrument_contract.rs`):
RT; salida finita en `[-1, 1]`; resultado independiente del troceo en bloques; cada evento de la `Song` en el
frame `anchor + frames_until_ceil(beats, frames_per_beat)`.
