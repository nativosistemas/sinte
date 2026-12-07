# Data Model: Caja de ritmos «Sinte Drums» (009)

Tipos de dominio en `sinte_core::drums` salvo que se indique otro sitio. Toda entrada externa se convierte
en estos tipos en la frontera ("parse, don't validate").

## Identificadores

| Tipo | Representación | Invariante |
|------|----------------|-----------|
| `Track` | `enum` de 8 variantes: `Kick, Snare, Clap, ClosedHat, OpenHat, LowTom, HighTom, Rim` | `index()` 0..8, orden fijo |
| `StepIndex` | `u8` | 0..16 |
| `PatternIndex` | `u8` | 0..16 (se muestra 1–16) |
| `Step` | `enum { Off = 0, Normal = 1, Accent = 2 }` | el valor 3 al leer = `Off` |
| `Velocity` | `u8` | 1..=127 (0 ya se ha convertido en Note Off en la frontera) |

## Parámetros (`DrumParamId`, 62 en total, ≤ 64 por la máscara de edición)

Identificador estable = posición en `DrumParamId::ALL`; los nuevos se añaden al final. La clave JSON y el
id del anfitrión salen de aquí.

### Por pista (8 × 4 = 32)

| Clave | Nombre | Rango | Defecto | Tipo / curva | Unidad |
|-------|--------|-------|---------|--------------|--------|
| `<pista>_level` | LEVEL | 0–1 | 0,8 | continuo, lineal | % |
| `<pista>_pan` | PAN | −1–1 | 0 | continuo, lineal | L/C/R |
| `<pista>_mute` | MUTE | 0–1 | 0 | toggle | — |
| `<pista>_solo` | SOLO | 0–1 | 0 | toggle | — |

Las pistas son `kick snare clap chat ohat ltom htom rim`.

### Sonido (24)

| Clave | Rango | Defecto | Curva | Unidad |
|-------|-------|---------|-------|--------|
| `kick_tune` | 30–120 | 50 | log | Hz |
| `kick_decay` | 50–2000 | 400 | log | ms |
| `kick_punch` | 0–1 | 0,5 | lineal | % |
| `kick_drive` | 0–1 | 0 | lineal | % |
| `snare_tune` | 100–400 | 180 | log | Hz |
| `snare_decay` | 50–1000 | 200 | log | ms |
| `snare_snappy` | 0–1 | 0,5 | lineal | % |
| `snare_tone` | 0–1 | 0,5 | lineal | % |
| `clap_decay` | 50–1500 | 300 | log | ms |
| `clap_tone` | 500–5000 | 1200 | log | Hz |
| `clap_spread` | 5–30 | 10 | lineal | ms |
| `chat_tune` | −12–12 | 0 | lineal | st |
| `chat_decay` | 10–500 | 60 | log | ms |
| `chat_tone` | 2000–16000 | 7000 | log | Hz |
| `ohat_tune` | −12–12 | 0 | lineal | st |
| `ohat_decay` | 100–2000 | 500 | log | ms |
| `ohat_tone` | 2000–16000 | 7000 | log | Hz |
| `ltom_tune` | 60–250 | 100 | log | Hz |
| `ltom_decay` | 50–1500 | 400 | log | ms |
| `htom_tune` | 120–500 | 200 | log | Hz |
| `htom_decay` | 50–1500 | 300 | log | ms |
| `rim_tune` | 200–1200 | 500 | log | Hz |
| `rim_decay` | 5–200 | 30 | log | ms |
| `rim_tone` | 0–1 | 0,5 | lineal | % |

### Secuenciador y salida (6)

| Clave | Rango | Defecto | Tipo | Unidad | En el preset |
|-------|-------|---------|------|--------|--------------|
| `seq` | 0–1 | 0 (la app suelta lo pone a 1 al arrancar) | toggle | — | **no** (FR-918) |
| `tempo` | 40–300 | 120 | continuo, lineal | BPM (`Unit::Bpm`, nueva) | sí |
| `swing` | 0,5–0,75 | 0,5 | continuo | % | sí |
| `accent` | 0–1 | 0,5 | continuo | % | sí |
| `pattern` | 1–16 | 1 | stepped | — | sí |
| `volume` | 0–1 | 0,8 | continuo (misma curva que VOLUME de Sinte) | dB | sí |

`seq` se guarda en el estado del plugin junto al preset (ver [contracts/plugin.md](contracts/plugin.md)).

## Estado compartido (`DrumShared`, `Arc`, solo atómicos)

| Campo | Tipo | Escribe | Lee |
|-------|------|---------|-----|
| `params` | `ParamStore<DrumParamId>` | GUI, plugin (anfitrión) | audio (`snapshot`) |
| `bank` | `PatternBank`: `[AtomicU32; 128]`, fila = `patrón · 8 + pista`, 2 bits por paso | GUI | audio |
| `play_request` | `AtomicBool` | GUI (app suelta) | audio, al inicio de bloque |
| `now_step` | `AtomicU8` (0..16, `0xFF` = parado) | audio | GUI (indicador) |
| `now_pattern` | `AtomicU8` | audio | GUI |
| `metrics` | `Arc<EngineMetrics>` | audio | monitor, GUI |

## Motor (`DrumMachine`, implementa `Instrument`)

- 8 `DrumVoice` (una por pista, `enum` sin `Box`), un `Sequencer`, un `Smoother` por parámetro continuo y
  un limitador final.
- `handle_event(NoteEvent)`: nota del mapa GM → disparo con su velocidad; nota 12–27 → patrón en espera;
  el resto se ignora. Note Off se ignora (FR-921).
- `set_host_transport(Option<HostTransport>)`: `HostTransport { tempo_bpm: f64, position_beats: f64,
  bar_start_beats: f64, playing: bool }`, saneado antes de llegar (tempo no finito o ≤ 0 ⇒ `None`).

### Estados del secuenciador

```text
          play_request=true / anfitrión playing           fin de compás
 Stopped ───────────────────────────────▶ Running ───────────────────▶ Running (patrón en espera → activo)
    ▲                                        │
    └────── play_request=false / anfitrión parado / seq = OFF ─┘   (las colas siguen sonando)
```

- `Running` y `seq = OFF`: el reloj avanza (el paso sigue al anfitrión) pero no dispara.
- Cambio de patrón: `Stopped` ⇒ inmediato; `Running` ⇒ en el paso 0 del siguiente compás. Si llegan varios
  cambios antes, gana el último en el tiempo (nota MIDI o automatización de `pattern`).

## Kit (preset) — `sinte_preset::drums::DrumKit`

| Campo | Tipo | Validación |
|-------|------|-----------|
| `name` | `String` | igual que Sinte (`validate_name`, ≤ 48 caracteres) |
| `values` | `[f32; 61]` (todos menos `seq`) | saneados por `ParamSpec::sanitize`; no finitos ⇒ archivo inválido |
| `patterns` | `[[Step; 16]; 8]` × 16 | 16 patrones × 8 filas × 16 caracteres `.xX`; cualquier otra cosa ⇒ archivo inválido |

Formato JSON exacto en [contracts/preset-format.md](contracts/preset-format.md).
