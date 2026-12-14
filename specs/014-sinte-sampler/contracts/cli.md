# Contract: Línea de comandos `sinte-sampler`

Mismas opciones globales, códigos de salida y convenciones que `sinte`
([001/contracts/cli.md](../../001-single-oscillator-synth/contracts/cli.md)).

```text
sinte-sampler [OPCIONES GLOBALES] [COMANDO]

Comandos:
  play      (por defecto) Abre el panel y el audio en tiempo real
  render    Renderiza una nota a un WAV estéreo f32 (sin audio ni pantalla)
  presets   Lista los presets de fábrica y de usuario
  devices   Lista dispositivos de salida de audio y puertos MIDI de entrada
```

## `sinte-sampler play`

Mismas opciones que `sinte play`: `--midi-port`, `--no-midi`, `--metrics-interval` y `--screenshot`
(smoke). Además, `--sample <ARCHIVO.wav>` carga un sample al arrancar (sobre el preset `Init`).

## `sinte-sampler render <SALIDA.wav>`

| Opción | Tipo | Rango | Defecto |
|--------|------|-------|---------|
| `--sample <ARCHIVO.wav>` | ruta | WAV admitido ([sample-loading](sample-loading.md)) | — |
| `--preset <NOMBRE\|RUTA>` | string | preset de fábrica, de usuario o ruta a un `.json` | `Init` |
| `--note` | u8 | 0..=127 | 60 |
| `--velocity` | u8 | 1..=127 | 100 |
| `--duration` | f32 | 0 < d ≤ 60 s (nota pulsada) | 1.0 |
| `--tail` | f32 | 0..=30 s | 2.0 |
| `--sample-rate` | u32 | 44100 \| 48000 \| 88200 \| 96000 | 48000 |
| `--force` | flag | — | false (no sobrescribe) |

- `--sample` y `--preset` se pueden combinar: el preset da los parámetros y `--sample` sustituye su sample.
  Sin `--sample`, se usa el sample del preset. Si el preset no tiene sample, sale con el código 2:
  `el preset «X» no tiene sample; usa --sample`.
- El sample se carga con `load_now` antes de empezar. La nota empieza en el frame 0 y se suelta en
  `duration`. Después suena la cola hasta `duration + tail`.
- Mismo sample, mismo preset, mismas opciones y misma frecuencia ⇒ mismos bytes (sin aleatoriedad).

| Código | Significado |
|--------|-------------|
| 0 | WAV escrito |
| 1 | error de E/S, preset ilegible o sample rechazado (mensaje de `SampleError`) |
| 2 | uso inválido (rango, archivo existente sin `--force`, preset de otro instrumento, preset sin sample) |

## `sinte-sampler presets`

Una línea por preset, primero los de fábrica en orden fijo y después los de usuario en orden alfabético:
`fábrica  <nombre>` / `usuario  <nombre>`.
