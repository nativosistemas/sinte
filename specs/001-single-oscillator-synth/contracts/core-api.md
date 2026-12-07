# Contract: API pública de `sinte-core`

Contrato estable entre crates. Cambiarlo requiere actualizar este archivo y sus tests de contrato.

## Traits de frontera

```rust
/// Fuente de parámetros leída por el hilo de audio. Implementaciones: ParamStore.
/// Contrato: `snapshot` es wait-free, no reserva memoria y nunca hace panic.
pub trait ParamSource: Send + Sync {
    fn snapshot(&self) -> OscillatorParams;
}

/// Destino de eventos de nota (GUI, MIDI). Implementaciones: EventProducer.
/// Contrato: `send` nunca bloquea; si la cola está llena devuelve Err(QueueFull)
/// y la implementación incrementa `EngineMetrics::dropped_events`.
pub trait NoteSink {
    fn send(&mut self, event: NoteEvent) -> Result<(), QueueFull>;
}

/// Forma de onda evaluable. `t` ∈ [0,1) es la fase normalizada, `dt` el incremento
/// normalizado por muestra (0, 0.5). Contrato: devuelve un valor finito en [-1.1, 1.1]
/// (el sobreimpulso de PolyBLEP está acotado) para cualquier entrada válida.
pub trait Shape: Sync {
    fn value(&self, t: f32, dt: f32, noise: &mut Noise) -> f32;
}
```

## Motor

```rust
impl Engine {
    pub fn new(sample_rate: SampleRate, seed: u64) -> Self;            // única reserva: ninguna
    pub fn set_params(&mut self, params: &OscillatorParams);            // fija destinos de suavizado
    pub fn handle_event(&mut self, event: NoteEvent);
    pub fn next_frame(&mut self) -> StereoFrame;                        // RT-safe
    pub fn render(&mut self, out: &mut [StereoFrame]);                  // RT-safe
    pub fn is_active(&self) -> bool;                                    // envolvente != Idle
}
```

Garantías: `next_frame`/`render` no reservan memoria, no hacen panic, y toda muestra es finita y
`|x| ≤ 1`. Mismo `seed` + misma secuencia de llamadas ⇒ misma salida bit a bit.

## Colas de eventos

```rust
pub fn event_queue(capacity: usize, metrics: Arc<EngineMetrics>) -> (EventProducer, EventConsumer);
impl EventConsumer { pub fn pop(&mut self) -> Option<NoteEvent>; }   // RT-safe
```

## Parámetros

```rust
impl ParamStore {
    pub fn new() -> Self;                                   // valores por defecto
    pub fn set(&self, id: ParamId, value: f32) -> Result<f32, ParamError>; // devuelve valor aplicado
    pub fn get(&self, id: ParamId) -> f32;
    pub fn reset(&self, id: ParamId);
}
pub fn spec(id: ParamId) -> &'static ParamSpec;
```

## `sinte-audio`

```rust
/// Procesador independiente del dispositivo (testeable sin hardware).
impl<P: ParamSource> AudioProcessor<P> {
    pub fn new(engine: Engine, params: Arc<P>, consumers: Vec<EventConsumer>) -> Self;
    pub fn process<T: FromSample<f32> + Copy>(&mut self, out: &mut [T], channels: usize); // RT-safe
}
pub fn start_output(config: OutputConfig, ...) -> Result<AudioOutput, AudioError>;
pub fn connect_midi(port_filter: Option<&str>, producer: EventProducer) -> Result<MidiConnection, MidiError>;
pub fn spawn_monitor(metrics: Arc<EngineMetrics>, interval: Duration) -> MonitorHandle; // para al Drop
```
