# Contract: API de `sinte_core::singer`

API pública que usan `sinte-preset`, `sinte-gui`, `sinte-app`, `sinte-mcp` y el Studio. Los tipos
están en el [data-model](../data-model.md). Todo lo marcado RT cumple el Principio I y lo comprueba
el test de contrato con contador de reservas.

## Texto (no RT, puro)

```rust
pub fn analyze(lyric: &Lyric) -> Result<LyricAnalysis, LyricError>;
pub fn syllabify(word: &str) -> Vec<String>;                       // para la tabla de SC-2203
pub fn to_phones(lyric: &Lyric) -> Result<Vec<Vec<Phone>>, LyricError>; // por palabra
pub fn assign(analysis: &LyricAnalysis, notes: &[ClipNote]) -> Assignment; // reparto (data-model)
impl Phone { pub fn ipa(self, dialect: Dialect) -> &'static str; pub const fn class(self) -> PhoneClass; }
```

## Articulación y motor

```rust
/// Lo que la articulación le pide al motor de sonido (R2). La spec 023 agrega un segundo motor.
pub trait VoiceBackend: Send {
    /// Prepara el motor (reserva todo aquí, nunca en `render`).
    fn new(sample_rate: SampleRate) -> Self where Self: Sized;
    /// Vuelve al silencio y fija la semilla del ruido (determinismo).
    fn reset(&mut self, seed: u64);
    /// RT: llena `out` (mono) siguiendo `frame`; `out.len() ≤ SINGER_CONTROL_FRAMES`.
    fn render(&mut self, frame: &VoiceFrame, out: &mut [f32]);
}

pub struct FormantBackend { /* fuente KLGLOTT88, cascada de 5 Svf, rama de fricación */ }
impl VoiceBackend for FormantBackend { /* … */ }

pub struct Articulator { /* estado por nota, portamento, vibrato, ADSR, agenda */ }
impl Articulator {
    pub fn next_frame(&mut self, params: &SingerParams) -> VoiceFrame;   // RT
}
```

## Instrumento

```rust
pub struct Singer<B: VoiceBackend = FormantBackend> { /* articulador + motor + Effects */ }

impl<B: VoiceBackend> Instrument for Singer<B> {
    type Params = SingerParams;           // set_params, handle_event, render, active_voices
}

impl<B: VoiceBackend> Singer<B> {
    pub fn new(sample_rate: SampleRate, shared: Arc<SingerShared>, lyrics: LyricLink) -> Self;
    pub fn schedule(&mut self, note: SungNote, due_in: u32);   // RT (R8)
    pub fn clear_schedule(&mut self);                         // RT
    pub fn is_ringing(&self) -> bool;                         // RT
}
```

- `handle_event(NoteOn)` canta la sílaba actual de la `LyricSheet` (o VOWEL) con `due_in = 0`
  y avanza el cursor al soltar. `NoteOff` empieza la coda y la release.
- `render` produce estéreo: el mono del motor pasa por PAN, VOLUME y `Effects` (los de Sinte), y
  después por `shaper::soft_knee`, como los otros instrumentos.
- Contrato de `Instrument`: render en bloques = render de una vez, con la misma semilla, los
  mismos eventos y las mismas agendas.

## Estado compartido y colas

```rust
pub struct SingerShared;          // ParamSource<Snapshot = SingerParams> + current_syllable: AtomicU32
pub fn lyric_link() -> (LyricSender, LyricLink);                 // rtrb ida + retiro, capacidad 2
impl LyricSender {
    pub fn send(&mut self, sheet: Box<LyricSheet>) -> Result<(), Box<LyricSheet>>;
    pub fn reset(&mut self) -> bool;                               // SingerCommand::Reset
    pub fn collect_retired(&mut self);                             // libera fuera del audio
}
```

## Studio

```rust
pub enum TrackKind { Sinte, Drums, Sampler, Singer }               // clave "voz"
impl Clip { pub fn with_lyric(self, lyric: Option<Lyric>) -> Self; pub fn lyric(&self) -> Option<&Lyric>; }
impl Song { pub fn syllable_at(&self, track: TrackIndex, event: usize) -> Option<SungSyllable>; } // RT
```

El motor del estudio, al comenzar cada bloque, agenda con `Singer::schedule` los Note On y Note Off
de las pistas VOZ que caen dentro de `SINGER_LOOKAHEAD_MS` y lleva un cursor de agenda por pista.
Al saltar, hacer loop o parar, llama a `clear_schedule` y recoloca ese cursor con
`Song::first_at_or_after`.
