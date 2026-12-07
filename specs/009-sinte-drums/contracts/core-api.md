# Contract: API de `sinte-core` (cambios de la spec 009)

Firmas orientativas; los nombres son los que fijan las tareas. Todo lo marcado **RT** cumple el Principio I.

## Generalizaciones (Sinte compila y se comporta igual)

```rust
/// Conjunto cerrado de parámetros con especificación estática.
pub trait ParamTable: Copy + Eq + 'static {
    const COUNT: usize;               // ≤ 64 (máscara de edición)
    fn all() -> &'static [Self];
    fn index(self) -> usize;          // 0..COUNT, estable
    fn key(self) -> &'static str;     // clave JSON
    fn from_key(key: &str) -> Option<Self>;
    fn spec(self) -> &'static ParamSpec<Self>;
}
impl ParamTable for ParamId { /* lo actual */ }

pub struct ParamSpec<Id = ParamId> { pub id: Id, /* resto igual */ }
pub struct ParamStore<Id: ParamTable = ParamId> { /* igual, con [AtomicU32; Id::COUNT] */ }

pub trait ParamSource: Send + Sync {
    type Snapshot;
    fn snapshot(&self) -> Self::Snapshot;          // RT, wait-free
}
// ParamStore<ParamId>: Snapshot = OscillatorParams (sin cambios)

/// Lo que el procesador de audio y el plugin saben hacer con un motor.
pub trait Instrument: Send {
    type Params;
    fn set_params(&mut self, params: &Self::Params);   // RT
    fn handle_event(&mut self, event: NoteEvent);      // RT
    fn render(&mut self, out: &mut [StereoFrame]);     // RT
    fn active_voices(&self) -> usize;                  // RT
}
impl Instrument for Engine { type Params = OscillatorParams; /* delega */ }
```

Contrato de `Instrument` (lo comprueba un test de contrato con las dos implementaciones):

- `render` llena `out` entero con valores finitos dentro de `[-1, 1]`;
- con los mismos parámetros, eventos, semilla y tamaños de bloque, el resultado no depende de cómo se
  parte el render en bloques.

## Módulo `sinte_core::drums`

```rust
pub enum Track { Kick, Snare, Clap, ClosedHat, OpenHat, LowTom, HighTom, Rim }
impl Track {
    pub const ALL: [Self; 8];
    pub fn from_gm_note(note: Note) -> Option<Self>;   // 36 38 39 42 46 45 50 37
    pub const fn gm_note(self) -> Note;
}
pub fn pattern_for_note(note: Note) -> Option<PatternIndex>;  // 12..=27 → 0..16

pub enum Step { Off, Normal, Accent }
impl Step { pub const fn next(self) -> Self; }  // Off → Normal → Accent → Off

pub enum DrumParamId { /* 62 variantes, ver data-model.md */ }
impl ParamTable for DrumParamId { /* … */ }
pub struct DrumParams { /* instantánea tipada */ }

pub struct PatternBank { /* [AtomicU32; 128] */ }
impl PatternBank {
    pub fn step(&self, p: PatternIndex, t: Track, s: StepIndex) -> Step;   // RT
    pub fn set_step(&self, p: PatternIndex, t: Track, s: StepIndex, v: Step);
    pub fn row(&self, p: PatternIndex, t: Track) -> u32;                   // RT
    pub fn pattern(&self, p: PatternIndex) -> [u32; 8];                    // COPY
    pub fn set_pattern(&self, p: PatternIndex, rows: [u32; 8]);            // PASTE / CLEAR
}

pub struct DrumShared { pub params: ParamStore<DrumParamId>, pub bank: PatternBank, /* … */ }
impl ParamSource for DrumShared { type Snapshot = DrumParams; }
impl DrumShared {
    pub fn request_play(&self, playing: bool);
    pub fn now_step(&self) -> Option<StepIndex>;
    pub fn now_pattern(&self) -> PatternIndex;
}

pub struct HostTransport { pub tempo_bpm: f64, pub position_beats: f64, pub bar_start_beats: f64, pub playing: bool }
impl HostTransport { pub fn new(/* crudos */) -> Option<Self>; }   // sanea en la frontera

pub struct DrumMachine { /* 8 voces, secuenciador, suavizadores, limitador */ }
impl DrumMachine {
    pub fn new(sample_rate: SampleRate, seed: u64, shared: Arc<DrumShared>) -> Self;
    pub fn set_params_immediate(&mut self, params: &DrumParams);   // render offline / carga de preset
    pub fn set_host_transport(&mut self, transport: Option<HostTransport>); // RT
    pub fn is_ringing(&self) -> bool;
}
impl Instrument for DrumMachine { type Params = DrumParams; }
```

## Constantes nuevas (`constants.rs`)

`DRUM_TRACKS = 8`, `DRUM_STEPS = 16`, `DRUM_PATTERNS = 16`, `DRUM_DECLICK_MS = 3.0`,
`DRUM_SEQ_VELOCITY = 100`, `DRUM_VELOCITY_RANGE_DB = 36.0`, `DRUM_PATTERN_NOTE_FIRST = 12`,
`MIN_TEMPO_BPM = 40.0`, `MAX_TEMPO_BPM = 300.0`, `MIN_SWING = 0.5`, `MAX_SWING = 0.75`,
`CLAP_BURSTS = 4`, `HAT_PARTIALS = 6`, `KICK_PITCH_ENV_MS = 30.0`, `TOM_SWEEP_MS = 20.0`.
