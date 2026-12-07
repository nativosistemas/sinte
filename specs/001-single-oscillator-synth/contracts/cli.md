# Contract: Línea de comandos `sinte`

```text
sinte [OPCIONES GLOBALES] [COMANDO]

Opciones globales:
  --log-format <pretty|json>     Formato de logs en stderr            [defecto: pretty]
  --log-level <error|warn|info|debug|trace>  Nivel si RUST_LOG no está definido [defecto: info]

Comandos:
  play      (por defecto) Abre la GUI y el audio en tiempo real
  render    Renderiza una nota a un WAV estéreo f32 (sin audio ni pantalla)
  devices   Lista dispositivos de salida de audio y puertos MIDI de entrada
```

## `sinte play`

| Opción | Tipo | Defecto | Descripción |
|--------|------|---------|-------------|
| `--midi-port <TEXTO>` | string (≤ 128 chars) | primer puerto | subcadena del nombre del puerto MIDI |
| `--no-midi` | flag | false | no conectar MIDI |
| `--metrics-interval <S>` | u64 1..=3600 | 10 | segundos entre logs `engine_metrics` |

## `sinte render <SALIDA.wav>`

| Opción | Tipo | Rango | Defecto |
|--------|------|-------|---------|
| `--note` | u8 | 0..=127 | 69 |
| `--seconds` | f32 | (0, 60] | 1.0 |
| `--sample-rate` | u32 | 44100 \| 48000 \| 88200 \| 96000 | 48000 |
| `--waveform` | enum | sine \| triangle \| square \| pulse \| saw \| noise | sine |
| `--coarse` | i8 | −24..=24 | 0 |
| `--fine` | f32 | −100..=100 | 0 |
| `--detune` | f32 | −50..=50 | 0 |
| `--phase-offset` | f32 | 0..=1 | 0 |
| `--stereo-phase` | f32 | 0..=1 | 0 |
| `--phase-rand` | f32 | 0..=1 | 0 |
| `--invert` | flag | — | false |
| `--pan` | f32 | −1..=1 | 0 |
| `--volume` | f32 | 0..=1 | 0.8 |
| `--seed` | u64 | — | 0 |
| `--force` | flag | — | false (no sobrescribe) |

Comportamiento: la nota se mantiene hasta `seconds − 30 ms` y luego se libera, de modo que el
archivo termina en silencio. Salida: WAV, 2 canales, `f32`, `sample_rate` indicado,
`round(seconds · sample_rate)` frames.

## Códigos de salida

| Código | Significado |
|--------|-------------|
| 0 | éxito |
| 1 | error de ejecución (E/S, dispositivo) |
| 2 | uso inválido (argumento fuera de rango, ruta inválida, archivo existente sin `--force`) |

stdout: solo salida útil (`devices`, resumen de `render`). stderr: logs.
