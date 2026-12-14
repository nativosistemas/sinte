# Data Model: Sampler «Sinte Sampler» (014)

Los tipos de dominio están en `sinte_core::sampler`, salvo que se indique otro sitio. Toda entrada
externa (WAV, preset, estado, MIDI, anfitrión, CLI) se convierte en estos tipos en la frontera
(«parse, don't validate»).

## Sample

### `SampleBuffer` (inmutable, compartido como `Arc<SampleBuffer>`)

| Campo | Tipo | Invariante |
|-------|------|-----------|
| `channels` | `Channels { Mono, Stereo }` | 1 o 2 canales |
| `sample_rate_hz` | `u32` | `MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ` = 8 000..=192 000 |
| `frames` | `u32` | `1..=MAX_SAMPLE_FRAMES` (11 520 000 = 60 s × 192 kHz) y `frames ≤ duración máx. × sample_rate_hz` |
| `data` | `Box<[f32]>` | `len == frames × canales`; entrelazado L,R; todos finitos |

Solo se construye con `SampleBuffer::new(channels, sample_rate_hz, data) -> Result<_, SampleError>`,
que comprueba todas las invariantes. `sinte-core` no lee archivos: recibe los datos ya decodificados.

### `SampleInfo` (lado no-RT, `sinte-preset`)

| Campo | Tipo | Uso |
|-------|------|-----|
| `id` | `u64` | identificador creciente de cada carga; el motor publica el que suena |
| `source` | `SampleRef` | de dónde viene (ver abajo) |
| `display_name` | `String` | nombre del archivo sin la ruta (lo que muestra el panel y los mensajes) |
| `duration_s`, `channels`, `sample_rate_hz` | — | información del panel (FR-1417) |
| `overview` | `SampleOverview` | 512 pares `(mín., máx.)` por canal mezclado, para `WaveView` |

### `SampleRef` (en presets, estado y proyectos)

| Variante | JSON | Invariante |
|----------|------|-----------|
| `None` | `null` | sin sample: el instrumento no suena |
| `Path(String)` | `{"path": "/ruta/absoluta.wav"}` | UTF-8, absoluta, `≤ MAX_SAMPLE_PATH_BYTES` (4096) |
| `Factory(FactorySample)` | `{"factory": "pad"}` | uno de `sine`, `pluck`, `pad`, `bass` |

### Estado de la carga (`SampleStatus`, lado no-RT, para la GUI)

```text
Empty ──LOAD/soltar/preset──▶ Loading ──ok──▶ Ready(SampleInfo)
  ▲                              │
  │                              ├─error──▶ Failed { name, reason }   (el sample anterior sigue sonando)
  └──────── descargar ───────────┴─no existe──▶ Missing { name }      (el resto del preset se aplica)
```

`Failed` y `Missing` se muestran en el panel hasta la siguiente carga válida (FR-1453).

### `SampleError` (lo que ve el usuario; nunca incluye la ruta)

| Variante | Mensaje (español) |
|----------|-------------------|
| `NotFound` | «No se encuentra el archivo `<nombre>`.» |
| `NotAFile` | «`<nombre>` no es un archivo.» |
| `TooLarge` | «`<nombre>` ocupa más de 64 MiB.» |
| `TooLong` | «`<nombre>` dura más de 60 s.» |
| `Empty` | «`<nombre>` no tiene audio.» |
| `NotWav` | «`<nombre>` no es un archivo WAV válido.» |
| `Unsupported { detail }` | «Formato no admitido: `<detail>` (se admiten WAV PCM de 16, 24 o 32 bits y float de 32 bits, mono o estéreo, de 8 a 192 kHz).» |
| `Truncated` | «`<nombre>` está incompleto o dañado.» |
| `NonFinite` | «`<nombre>` contiene valores no válidos.» |
| `PathNotUtf8` | «La ruta de `<nombre>` no se puede guardar en el preset.» |
| `Io { kind }` | «No se pudo leer `<nombre>`: `<kind>`.» |

## Región de reproducción

### `SampleRegion` (frames del sample, calculada por nota y en cada vuelta de loop)

Se construye con `SampleRegion::new(params, frames)`, que corrige los valores incoherentes a la
combinación válida más cercana (FR-1423, FR-1425), en este orden:

1. `start = fraction_to_frame(START, frames)`, `end = fraction_to_frame(END, frames)`;
   si `end < start + MIN_REGION_FRAMES` ⇒ `end = min(start + MIN_REGION_FRAMES, frames)` y, si aún no
   cabe, `start = end − MIN_REGION_FRAMES` (saturado a 0). `MIN_REGION_FRAMES = 64`.
2. `loop_start`, `loop_end` se saturan a `[start, end]`; si `loop_end < loop_start + MIN_REGION_FRAMES`
   ⇒ se aplica la misma corrección dentro de `[start, end]`.
3. `xfade = min(CROSSFADE × loop_len, loop_len / 2, loop_start − start)` (research R6).

| Campo | Tipo | Invariante |
|-------|------|-----------|
| `start`, `end` | `u32` | `0 ≤ start < end ≤ frames`, `end − start ≥ min(64, frames)` |
| `loop_start`, `loop_end` | `u32` | `start ≤ loop_start < loop_end ≤ end` |
| `xfade` | `u32` | `≤ (loop_end − loop_start) / 2` y `≤ loop_start − start` |

Un sample de menos de 64 frames usa todo el sample como región.

## Posición (`sinte_core::phase`)

| Tipo / función | Representación | Contrato |
|----------------|----------------|----------|
| `SamplePos` | `u64` Q32.32 | `frame() = (pos >> 32)` como `usize` con `try_from`; `fraction()` en `[0, 1)` (cast auditado); sin vuelta de ciclo |
| `sample_increment(ratio: f64) -> u64` | Q32.32 | `ratio` no finito ⇒ 0; saturado a `[MIN_PLAYBACK_RATIO, MAX_PLAYBACK_RATIO]` = `[2⁻¹⁰, 2⁶]`; redondeo al más cercano |
| `fraction_to_frame(fraction: f32, frames: u32) -> u32` | — | `fraction` saturada a `[0, 1]`; `round(fraction × frames)`; no finito ⇒ 0 |

## Parámetros (`SamplerParamId`, 32 en total, ≤ 64 por la máscara de edición)

Identificador estable = posición en `SamplerParamId::ALL`; los nuevos se añaden al final. La clave JSON
y el id del anfitrión salen de aquí. Donde dice «= Sinte», el rango, el defecto, la curva y la unidad
son exactamente los de la clave homónima de `ParamId` (se comparten las constantes).

### PLAYBACK (9)

| # | Clave | Rango | Defecto | Tipo / curva | Unidad |
|---|-------|-------|---------|--------------|--------|
| 0 | `root` | 0–127 | 60 | entero | nota (C4 = 60), `Unit::Note`: se muestra «C4» y el DAW acepta «C4» o «60» |
| 1 | `transpose` | −24–24 | 0 | entero | st |
| 2 | `fine` | −100–100 | 0 | continuo, lineal | ct |
| 3 | `start` | 0–1 | 0 | continuo, lineal | % |
| 4 | `end` | 0–1 | 1 | continuo, lineal | % |
| 5 | `mode` | ONE-SHOT, LOOP | ONE-SHOT | elección | — |
| 6 | `loop_start` | 0–1 | 0 | continuo, lineal | % |
| 7 | `loop_end` | 0–1 | 1 | continuo, lineal | % |
| 8 | `crossfade` | 0–1 | 0,1 | continuo, lineal | % del loop |

### AMP (5)

| # | Clave | Rango | Defecto | Tipo / curva | Unidad |
|---|-------|-------|---------|--------------|--------|
| 9 | `attack` | = Sinte | `DECLICK_ATTACK_MS` | = Sinte | ms |
| 10 | `decay` | = Sinte | = Sinte | = Sinte | ms |
| 11 | `sustain` | = Sinte | **1** | = Sinte | % |
| 12 | `release` | = Sinte | **150** | = Sinte | ms |
| 13 | `velocity` | 0–1 | 0,5 | continuo, lineal | % |

### FILTER (9)

`filter_type`, `cutoff`, `resonance`, `filter_env_amount`, `key_track`, `filter_attack`, `filter_decay`,
`filter_sustain`, `filter_release` (# 14–22): todos = Sinte, salvo el defecto de `cutoff` =
`MAX_CUTOFF_HZ` (filtro abierto: el sample suena igual que el archivo).

### EFFECTS (7)

`chorus_mode`, `delay_time`, `delay_feedback`, `delay_mix`, `reverb_size`, `reverb_damp`, `reverb_mix`
(# 23–29): todos = Sinte (mezclas en 0 por defecto: efectos apagados).

### OUTPUT (2)

| # | Clave | Rango | Defecto | Tipo / curva | Unidad |
|---|-------|-------|---------|--------------|--------|
| 30 | `volume` | = Sinte | 0,8 | = Sinte | % |
| 31 | `pan` | = Sinte | 0 | = Sinte | L/C/R |

### `SamplerParams` (instantánea que consume el motor)

Agrupa los valores ya saneados: `PlaybackParams` (root, transpose, fine, region en fracciones, mode,
crossfade), `AmpParams` (ADSR + velocity), `FilterParams` y `EffectsParams` (los tipos de Sinte, sin
cambios), `volume` y `pan`. `SamplerShared::snapshot()` la construye sin reservar memoria.

## Motor

### `Sampler`

| Campo | Tipo | Nota |
|-------|------|------|
| `voices` | `[SamplerVoice; MAX_VOICES]` | array fijo |
| `current`, `previous` | `Option<Arc<SampleBuffer>>` | `previous` solo existe mientras alguna voz lo funde |
| `current_id` | `u64` | publicado en `SamplerShared::active_sample_id` |
| `swaps` | `rtrb::Consumer<SampleSwap>` | capacidad `SAMPLE_SWAP_QUEUE` = 4 |
| `retired` | `rtrb::Producer<Arc<SampleBuffer>>` | capacidad `SAMPLE_RETIRE_QUEUE` = 4 |
| `effects`, `volume`, `pan` | `Effects`, `Smoother` × 2 | como Sinte |

Reglas por bloque (antes de renderizar): (1) si `previous` existe y ninguna voz lo usa, se empuja a
`retired` (siempre hay hueco: se comprobó al aceptar el swap); (2) si `previous` es `None`, `retired`
tiene hueco y `swaps` tiene un mensaje, se aplica: `current → previous`, las voces sonando pasan a
fundirse sobre `Previous`, el nuevo `current` y su `id` se publican.

### `SamplerVoice`

| Campo | Tipo | Nota |
|-------|------|------|
| `note`, `age`, `held` | `Option<Note>`, `u64`, `bool` | para `voice_alloc::pick` (`VoiceSlot`) |
| `main` | `Option<Reader>` | lector que suena |
| `tail` | `Option<Reader>` | lector que se funde en 3 ms (research R7) |
| `amp_env`, `filter_env` | `AdsrEnvelope` × 2 | como Sinte |
| `filter` | `StereoFilter` | como Sinte |
| `gain` | `f32` | ganancia de velocidad (research R12) |

### `Reader`

| Campo | Tipo | Nota |
|-------|------|------|
| `slot` | `SampleSlot { Current, Previous }` | qué sample lee (sin `Arc`) |
| `pos` | `SamplePos` | Q32.32 |
| `increment` | `u64` | Q32.32 |
| `region` | `SampleRegion` | recalculada al empezar y en cada vuelta |
| `fade` | `Option<(remaining_frames: u32, total_frames: u32)>` | fundido de salida lineal |

Transiciones de una voz:

```text
Idle ──NoteOn──▶ Playing(main) ──NoteOff──▶ Releasing ──fin del ADSR──▶ Idle
                    │  ▲                         │
   NoteOn misma nota│  │ main nuevo              │ ONE-SHOT: llega a END (fundido 3 ms) ──▶ Idle
   o robo de voz    ▼  │                         │
                 main → tail (fundido 3 ms) ─────┘
   Swap de sample: main y tail pasan a leer Previous y se funden en 3 ms ──▶ Idle
```

## Presets, estado y Studio (`sinte-preset`)

| Entidad | Contenido | Límite |
|---------|-----------|--------|
| `SamplerPreset` | `name`, los 32 valores por clave, `sample: SampleRef` | JSON ≤ 64 KiB |
| Estado del plugin | el `SamplerPreset` actual | ≤ 64 KiB |
| Pista SAMPLER del Studio | `TrackState { kind: Sampler, sound: Sound::Sampler(SamplerPreset), … }` | proyecto ≤ 4 MiB (`MAX_PROJECT_BYTES`) |

Formato exacto en [contracts/preset-format.md](contracts/preset-format.md).
