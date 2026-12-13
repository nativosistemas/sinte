# Contract: API de `sinte-core` (cambios de la spec 014)

Las firmas son orientativas; los nombres definitivos los fijan las tareas. Todo lo marcado **RT** cumple
el Principio I. Lo que no aparece aquí (Sinte, Drums, Studio) no cambia de comportamiento.

## Refactor compartido: `voice_alloc`

```rust
/// Lo que la elección de voz necesita saber de una voz.
pub trait VoiceSlot {
    fn is_idle(&self) -> bool;
    fn is_held(&self) -> bool;
    fn note(&self) -> Option<Note>;
    fn age(&self) -> u64;
}

/// Voz para una nota nueva: la que ya suena con esa nota → una libre → la liberada más antigua →
/// la más antigua. `None` solo si `voices` está vacío. RT.
pub fn pick<V: VoiceSlot>(voices: &[V], note: Note) -> Option<usize>;
```

`Engine` (Sinte) pasa a usar `pick` sin cambiar su comportamiento: sus pruebas existentes no se tocan.

## `phase.rs`: posición en el sample

```rust
/// Posición en un sample, Q32.32 (frame entero en los 32 bits altos). Sin vuelta de ciclo.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct SamplePos(pub u64);
impl SamplePos {
    pub const fn from_frame(frame: u32) -> Self;
    pub const fn advanced(self, increment: u64) -> Self;   // saturating_add
    pub fn frame(self) -> usize;                            // try_from, sin cast con pérdida
    pub fn fraction(self) -> f32;                           // [0, 1), cast auditado
}
/// Incremento Q32.32 para una relación de velocidad (research R5). No finito ⇒ 0.
pub fn sample_increment(ratio: f64) -> u64;
/// Frame de una fracción `0..=1` del sample. No finito ⇒ 0.
pub fn fraction_to_frame(fraction: f32, frames: u32) -> u32;
```

## `sinte_core::sampler`

```rust
pub struct SampleBuffer { /* ver data-model */ }
impl SampleBuffer {
    pub fn new(channels: Channels, sample_rate_hz: u32, data: Box<[f32]>) -> Result<Self, SampleErrorKind>;
    pub fn frame(&self, index: usize) -> StereoFrame;      // RT; fuera de rango ⇒ silencio
    pub fn frames(&self) -> u32;
    pub fn sample_rate_hz(&self) -> u32;
    pub fn channels(&self) -> Channels;
}

pub struct SampleSwap { pub buffer: Option<Arc<SampleBuffer>>, pub id: u64 }

/// Extremo no-RT de las colas del motor (lo usa `sinte_preset::sampler::SampleLoader`).
pub struct SampleLink {
    pub swaps: rtrb::Producer<SampleSwap>,
    pub retired: rtrb::Consumer<Arc<SampleBuffer>>,
}

pub enum SamplerParamId { /* 32, ver data-model */ }
impl ParamTable for SamplerParamId { /* … */ }
pub struct SamplerParams { /* instantánea saneada */ }

/// Parámetros atómicos + estado publicado por el motor.
pub struct SamplerShared { /* ParamStoreOf<SamplerParamId>, active_sample_id: AtomicU64, metrics */ }
impl ParamSource for SamplerShared { type Snapshot = SamplerParams; /* RT */ }
impl SamplerShared {
    pub fn active_sample_id(&self) -> u64;                  // 0 = sin sample
}

pub struct Sampler { /* ver data-model */ }
impl Sampler {
    /// Reserva todo aquí. Devuelve el motor y el extremo no-RT de sus colas.
    pub fn new(sample_rate: SampleRate, shared: Arc<SamplerShared>) -> (Self, SampleLink);
    /// Fija el sample sin pasar por la cola (render offline y creación del motor). No-RT.
    pub fn set_sample_immediate(&mut self, buffer: Option<Arc<SampleBuffer>>, id: u64);
}
impl Instrument for Sampler { type Params = SamplerParams; /* set_params, handle_event, render, active_voices: RT */ }
```

## Studio

```rust
pub enum TrackKind { Sinte, Drums, Sampler }   // ALL pasa a 3 tipos; code() estable: 0, 1, 2
```

Cada ranura del `StudioEngine` crea su `Sampler` (y sus colas) en `StudioEngine::new`, junto a `Engine` y
`DrumMachine`. `StudioEngine::new` devuelve también los 8 `SampleLink`, uno por ranura.

## Constantes nuevas (`constants.rs`)

| Constante | Valor | Uso |
|-----------|-------|-----|
| `MAX_SAMPLE_FILE_BYTES` | `64 × 1024 × 1024` | FR-1412 |
| `MAX_SAMPLE_SECONDS` | `60` | FR-1412 |
| `MIN_SAMPLE_RATE_HZ` / `MAX_SAMPLE_RATE_HZ` | `8_000` / `192_000` | FR-1411 |
| `MAX_SAMPLE_FRAMES` | `MAX_SAMPLE_SECONDS × MAX_SAMPLE_RATE_HZ` | R2 |
| `MAX_SAMPLE_PATH_BYTES` | `4096` | R9 |
| `MIN_PLAYBACK_RATIO` / `MAX_PLAYBACK_RATIO` | `2⁻¹⁰` / `2⁶` | R5 |
| `MIN_REGION_FRAMES` | `64` | data-model |
| `SAMPLER_DECLICK_MS` | `3.0` | R7 |
| `SAMPLER_VELOCITY_RANGE_DB` | `36.0` | R12 |
| `SAMPLE_SWAP_QUEUE` / `SAMPLE_RETIRE_QUEUE` | `4` / `4` | R4 |
| `SAMPLE_RETIRE_POLL_MS` | `100` | R4 (lado no-RT) |
| `SAMPLE_OVERVIEW_POINTS` | `512` | vista de la onda |

## Pruebas de contrato

1. `instrument_contract.rs` incluye `Sampler`: salida finita en `[-1, 1]`, independiente del tamaño de
   bloque y **sin reservas ni liberaciones**, también con swaps de sample entre bloques (contador de
   reservas global de las pruebas existentes).
2. `voice_alloc::pick` da exactamente la misma voz que el `voice_for` actual en una batería de casos
   (prueba de caracterización escrita antes del refactor).
3. `sample_increment(2.0)` = `2 << 32`; `sample_increment(1.0) = 1 << 32`; los extremos saturan; NaN ⇒ 0.
