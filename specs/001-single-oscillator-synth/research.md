# Research: Sintetizador de un oscilador

Formato: **Decision / Rationale / Alternatives considered**.

## R1. Representación de la fase

- **Decision**: acumulador `u32` en punto fijo Q0.32.
- **Rationale**: el desborde aritmético (`wrapping_add`) implementa la vuelta de ciclo sin ramas ni
  `fmod`; no hay deriva acumulada como con `f32` (que pierde resolución tras horas); la resolución
  de frecuencia a 48 kHz es 48000 / 2³² ≈ 11 µHz.
- **Alternatives**: `f32` normalizado (deriva y error de redondeo con frecuencias bajas); `f64`
  (correcto pero requiere `fract()`/ramas y no es más preciso en la práctica).

## R2. Tipo de muestra y formato interno

- **Decision**: `f32` en todo el camino interno; conversión al formato del dispositivo solo en el borde.
- **Rationale**: es el formato nativo de la mayoría de backends (CoreAudio, WASAPI, PipeWire) y 24 bits
  de mantisa superan el rango dinámico de cualquier DAC.
- **Alternatives**: `f64` (doble de ancho de banda de memoria sin beneficio audible); punto fijo `i32`
  (complica el DSP y no aporta en CPUs con FPU).

## R3. Antialiasing

- **Decision**: PolyBLEP de 2 muestras para cuadrada, pulso y sierra; triángulo ingenuo.
- **Rationale**: coste O(1) por muestra, sin tablas ni memoria; reduce el aliasing ~20–30 dB, suficiente
  para un oscilador de este tipo. El triángulo solo tiene discontinuidad de pendiente (aliasing bajo).
- **Alternatives**: wavetables con mipmaps (memoria y generación previa), BLIT/minBLEP (más complejo).

## R4. Comunicación entre hilos

- **Decision**: parámetros en `AtomicU32` (bits de `f32`, `Relaxed`); notas en colas `rtrb` SPSC,
  una por productor (GUI, MIDI).
- **Rationale**: lectura sin bloqueo y sin alloc en el hilo de audio; cada parámetro es independiente,
  así que no se requiere ordenación entre ellos. Una cola por productor mantiene la garantía SPSC sin
  necesitar MPSC con locks.
- **Alternatives**: `Mutex<Params>` (puede bloquear el audio: prohibido); `crossbeam-channel`
  (MPMC, puede reservar memoria); triple buffer (innecesario para valores escalares independientes).

## R5. Backend de audio

- **Decision**: `cpal` 0.18.
- **Rationale**: estándar de facto en Rust, multiplataforma, API de callback, sin `unsafe` en nuestro código.
- **Alternatives**: `jack` (solo JACK), PortAudio vía FFI (requiere `unsafe` y librería C).

## R6. MIDI

- **Decision**: `midir` 0.11; conexión a un puerto (el primero o el que coincida con `--midi-port`).
- **Rationale**: multiplataforma, callback en hilo propio que alimenta una cola SPSC propia.
- **Alternatives**: ALSA seq directo (no portable).

## R7. GUI

- **Decision**: `eframe`/`egui` 0.37 con widgets dibujados a mano (`Painter`, `Mesh` con colores por
  vértice para degradados metálicos).
- **Rationale**: inmediato, sin `unsafe` en nuestro código, testeable, fácil de dibujar perillas y
  degradados; un solo binario.
- **Alternatives**: `iced` (más ceremonia para widgets custom), `vizia`/`nih-plug` (orientado a plugins:
  fuera de alcance), `slint` (DSL adicional).

## R8. Logging y monitoreo

- **Decision**: `tracing` + `tracing-subscriber` (`env-filter`, `json`); métricas en atómicos leídas por
  un hilo monitor con `recv_timeout` (permite parada limpia).
- **Rationale**: logs estructurados con campos; ninguna llamada de logging en el hilo de audio.
- **Alternatives**: `log` + `env_logger` (sin campos estructurados ni JSON nativo); exportar Prometheus
  (YAGNI en una app de escritorio).

## R9. CLI y render offline

- **Decision**: `clap` 4 (derive) + `hound` (WAV estéreo `f32`). Render en bloques de 512 frames con búfer reutilizado.
- **Rationale**: validación declarativa de rangos (código de salida 2 en error), WAV sin dependencias nativas.
- **Alternatives**: `pico-args` (menos validación), `symphonia` (solo lectura).

## R10. Cadena de suministro y CI

- **Decision**: GitHub Actions con permisos mínimos (`contents: read`), `cargo-deny`, `cargo-audit`,
  `gitleaks`, `cargo-llvm-cov`, matriz Linux/Windows/macOS, Dependabot (cargo + actions), release con
  SBOM CycloneDX (`cargo-cyclonedx`), `SHA256SUMS` y attestation de procedencia de build.
- **Rationale**: cubre SAST básico (clippy), SCA (deny/audit), secretos, reproducibilidad y procedencia.
- **Alternatives**: solo `cargo-audit` (no cubre licencias ni orígenes de crates).

## R11. Semilla y determinismo

- **Decision**: toda aleatoriedad (ruido, PHASE RAND) proviene de `Noise` (xorshift64*) con semilla
  explícita. En vivo la semilla se deriva de la hora; en render es `--seed` (por defecto 0).
- **Rationale**: SC-006 (renders idénticos byte a byte) y tests reproducibles.
