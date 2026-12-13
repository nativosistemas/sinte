# Contract: Carga de samples (`sinte_preset::sampler`)

## Archivos admitidos (FR-1411, FR-1412)

| Aspecto | Admitido |
|---------|----------|
| Contenedor | RIFF/WAVE (`WAVE_FORMAT_PCM`, `WAVE_FORMAT_IEEE_FLOAT` o `WAVE_FORMAT_EXTENSIBLE` con esos subformatos) |
| Muestras | PCM entero de 16, 24 o 32 bits; float de 32 bits |
| Canales | 1 o 2 |
| Frecuencia | 8 000–192 000 Hz |
| Tamaño del archivo | ≤ 64 MiB (`MAX_SAMPLE_FILE_BYTES`) |
| Duración | 1 frame – 60 s |

Conversión a `f32`: enteros de `n` bits ÷ `2^(n−1)`; float tal cual, rechazando cualquier valor no
finito. Los valores fuera de `[-1, 1]` en float se conservan (el limitador de salida los contiene).

## API

```rust
/// Lee y valida un WAV (research R3). Función pura sobre un lector; no hace panic con ninguna entrada.
pub fn read_wav<R: Read>(reader: R, file_len: u64, name: &str) -> Result<SampleBuffer, SampleError>;

/// Abre `path` (sin carrera comprobar/usar: tamaño leído del descriptor abierto) y llama a `read_wav`.
pub fn load_path(path: &Path, id: u64) -> Result<LoadedSample, SampleError>;
/// Sample de fábrica incrustado, decodificado con `read_wav`.
pub fn load_factory(id: FactorySample) -> Result<LoadedSample, SampleError>;

pub struct LoadedSample { pub buffer: Arc<SampleBuffer>, pub info: SampleInfo }

/// Único productor de swaps de un motor. Vive en el lado no-RT (app, plugin, Studio).
pub struct SampleLoader { /* SampleLink, hilo sample-loader, estado compartido con la GUI */ }
impl SampleLoader {
    pub fn new(link: SampleLink) -> Self;          // arranca el hilo sample-loader
    pub fn request(&self, source: SampleRef);      // asíncrono (GUI): no bloquea
    pub fn load_now(&self, source: &SampleRef, origin: LoadOrigin) -> Result<SampleInfo, SampleError>; // síncrono
    pub fn status(&self) -> SampleStatus;          // para el panel
    pub fn current(&self) -> Option<Arc<SampleBuffer>>; // para reconstruir el motor (cambio de frecuencia)
    pub fn service(&self);                         // vacía el retiro y reintenta el swap pendiente
}
```

## Garantías

- Ninguna entrada (archivo, cabecera o bytes aleatorios) provoca un panic, un cuelgue ni una reserva
  mayor que `MAX_SAMPLE_FRAMES × 2 × 4` bytes.
- Un error deja el sample anterior sonando y `status()` en `Failed`.
- Las cargas pedidas mientras otra está en curso se encolan; si se acumulan, gana la última.
- El último `drop` de un `SampleBuffer` ocurre siempre en el hilo `sample-loader` o en el hilo que llama a
  `load_now`, nunca en el hilo de audio.
- `load_now` y `request` publican el mismo `SampleInfo.id` que el motor expone en `active_sample_id`
  cuando el swap se aplica.

## Corpus de pruebas (`crates/sinte-preset/tests/fixtures/wav/`)

Generados por la propia prueba o versionados (todos < 4 KiB, salvo los de límite, que se generan en
`tempdir`). Versionados: `text.wav`, `json.wav`, `png.wav`, `empty.wav`, `adpcm.wav`,
`float64.wav` y `declares-2gib.wav`:

| Caso | Resultado |
|------|-----------|
| mono/estéreo × 16/24/32 bits × float32 × 8/44,1/48/192 kHz | se carga; ida y vuelta con `hound` exacta |
| 0 frames | `Empty` |
| 60 s + 1 frame a 8 kHz | `TooLong` |
| archivo de 64 MiB + 1 byte | `TooLarge` (sin leer los datos) |
| cabecera que declara 2 GiB de datos en un archivo de 1 KiB | `Truncated`, sin reservar 2 GiB |
| 8 bits, 3 canales, 4 kHz, 384 kHz, float64, ADPCM | `Unsupported` |
| texto plano, JSON, PNG, archivo vacío | `NotWav` |
| float con NaN / ±inf | `NonFinite` |
| directorio | `NotAFile` |
| proptest: 0–4 KiB de bytes aleatorios con o sin cabecera RIFF válida | `Err` o `Ok`, nunca panic |
