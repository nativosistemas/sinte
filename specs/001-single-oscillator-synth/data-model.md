# Data Model: Sintetizador de un oscilador

Todos los tipos viven en `sinte-core` salvo que se indique lo contrario.

## OscillatorParams (instantánea de parámetros, `Copy`)

| ParamId | Campo | Tipo Rust | Rango | Defecto | Unidad (GUI) | Suavizado | Control GUI |
|---------|-------|-----------|-------|---------|--------------|-----------|-------------|
| `Waveform` | `waveform` | `Waveform` (enum) | Sine, Triangle, Square, Pulse, Saw, Noise | `Sine` | — | no (cambio inmediato) | rejilla de iconos |
| `Invert` | `invert` | `bool` | — | `false` | — | sí (polaridad ±1, 10 ms) | botón ⇅ |
| `Coarse` | `coarse_semitones` | `i8` | −24 ..= +24 (paso 1) | 0 | `st` | sí (pitch) | perilla con valor al centro |
| `Fine` | `fine_cents` | `f32` | −100 ..= +100 | 0 | `ct` | sí (pitch) | perilla |
| `Detune` | `detune_cents` | `f32` | −50 ..= +50 | 0 | `ct` | sí | deslizador vertical |
| `PhaseOffset` | `phase_offset` | `f32` (ciclos) | 0 ..= 1 | 0 | `%` | sí | deslizador vertical |
| `StereoPhase` | `stereo_phase` | `f32` (ciclos) | 0 ..= 1 | 0 | `%` | sí | perilla ⧓ |
| `PhaseRand` | `phase_rand` | `f32` | 0 ..= 1 | 0 | `%` | no (se lee en note-on) | perilla barra inferior |
| `Pan` | `pan` | `f32` | −1 ..= +1 | 0 | `L/C/R` | sí | perilla |
| `Volume` | `volume` | `f32` (lineal) | 0 ..= 1 | 0,8 | `dB` | sí | perilla grande |
| `Release` | `release_ms` | `f32` (ms, curva logarítmica) | 30 ..= 5000 | 30 | `ms` / `s` | no (afecta solo a la pendiente) | franja ENVELOPE |
| `Attack` | `attack_ms` | `f32` (ms, curva logarítmica) | 5 ..= 5000 | 5 | `ms` / `s` | no (afecta solo a la pendiente) | franja ENVELOPE |
| `Decay` | `decay_ms` | `f32` (ms, curva logarítmica) | 5 ..= 5000 | 300 | `ms` / `s` | no (afecta solo a la pendiente) | franja ENVELOPE |
| `Sustain` | `sustain` | `f32` (nivel lineal) | 0 ..= 1 | 1 | `%` | sí (deslizamiento de 30 ms) | franja ENVELOPE |

Reglas de validación (`ParamStore::set` y `ParamSpec::sanitize`):

1. Valor no finito → se ignora, se conserva el anterior; `set` devuelve `Err(ParamError::NotFinite)`.
2. Valor fuera de rango → clamp al rango.
3. Parámetros discretos (`Waveform`, `Invert`, `Coarse`) → redondeo al entero más cercano antes del clamp.

Semántica DSP:

- Frecuencia por canal: `f = 440 · 2^((nota − 69 + coarse + (fine ± detune/2)/100) / 12)` Hz, con `−` para L
  y `+` para R, calculada en `f64` y saturada a `[1 Hz, 0,45 · sample_rate]`.
- Fase de lectura: `L = acc_L + offset`, `R = acc_R + offset + stereo_phase` (todo en Q0.32, `wrapping_add`).
- PHASE RAND: al iniciar una nota desde silencio, `acc_L = acc_R = rand_u32 · phase_rand`.
- Ganancias de pan: `θ = (pan + 1) · π/4`, `gL = cos θ`, `gR = sin θ`.
- Salida: `muestra · polaridad · envolvente · volumen · g{L,R}`, saneada (`NaN → 0`) y saturada a `[-1, 1]`.

## ParamSpec

| Campo | Tipo | Descripción |
|-------|------|-------------|
| `id` | `ParamId` | identificador estable (índice en `ParamStore`) |
| `name` | `&'static str` | etiqueta corta para la GUI (`"COARSE"`) |
| `min`, `max`, `default` | `f32` | rango y valor por defecto |
| `kind` | `ParamKind` | `Continuous` / `Stepped` / `Toggle` / `Choice(n)` |
| `unit` | `Unit` | `None`, `Semitones`, `Cents`, `Percent`, `Decibels`, `Pan` |

## NoteEvent

| Variante | Campos | Reglas |
|----------|--------|--------|
| `NoteOn` | `note: Note (u8 0..=127)`, `velocity: u8 (1..=127)` | `velocity == 0` se convierte en `NoteOff` en la frontera |
| `NoteOff` | `note: Note` | ignorado si la nota no está pulsada |
| `AllNotesOff` | — | vacía la pila y lanza release (GUI pierde el foco, pánico MIDI CC 123) |

`Note` es un newtype que solo puede construirse con `Note::new(u8) -> Option<Note>` (≤ 127).

## NoteStack

- Capacidad fija `MAX_HELD_NOTES = 16` (`[Note; 16]` + `len: usize`), sin reservas.
- `push(note)`: si ya existe se mueve a la cima; si está llena se ignora (`false`).
- `remove(note)`, `top() -> Option<Note>`, `clear()`.

### Transiciones de estado de la voz

```text
            NoteOn (pila vacía)              NoteOn en legato (pila no vacía)
  Idle ───────────────────────────▶ Attack ◀── cambia pitch; vuelve a Attack solo si nivel < 1
   ▲  reset fase (+PHASE RAND)        │ nivel = 1                      (sin reset de fase)
   │                                  ▼
   │                                Decay ── 1 → SUSTAIN en DECAY ms
   │                                  │ nivel = SUSTAIN
   │                                  ▼
   │                               Sustain ── sigue a SUSTAIN (deslizamiento 30 ms)
   │                                  │ NoteOff y pila vacía / AllNotesOff
   │        nivel = 0                 ▼
   └──────────────────────────── Release ──── NoteOn ──▶ Attack (desde el nivel actual, sin reset de fase)
                                  nivel actual → 0 en RELEASE ms
```

## EngineMetrics (atómicos, compartido `Arc`)

| Campo | Tipo | Escribe | Lee |
|-------|------|---------|-----|
| `callbacks` | `AtomicU64` | audio | monitor/GUI |
| `frames` | `AtomicU64` | audio | monitor |
| `stream_errors` (xruns/errores) | `AtomicU64` | callback de error cpal | monitor/GUI |
| `dropped_events` | `AtomicU64` | productores de eventos | monitor/GUI |
| `load_permille` | `AtomicU32` | audio (último callback) | GUI |
| `peak_load_permille` | `AtomicU32` | audio (`fetch_max`) | monitor (`swap(0)`) |
| `state` | `AtomicU8` → `StreamState` | backend | GUI/monitor |

`StreamState`: `Stopped`, `Running`, `Failed`.

## RenderRequest (`sinte-app`, validado)

| Campo | Tipo | Validación |
|-------|------|------------|
| `note` | `Note` | 0..=127 |
| `seconds` | `f32` | `(0, 60]` |
| `sample_rate` | `SampleRate` | ∈ {44100, 48000, 88200, 96000} |
| `params` | `OscillatorParams` | según tabla superior |
| `seed` | `u64` | — |
| `output` | `PathBuf` | extensión `.wav`; directorio padre existente; no existe salvo `--force` |
