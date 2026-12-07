# Contract: Línea de comandos `sinte-drums`

Mismas opciones globales, códigos de salida y convenciones que `sinte`
([001/contracts/cli.md](../../001-single-oscillator-synth/contracts/cli.md)).

```text
sinte-drums [OPCIONES GLOBALES] [COMANDO]

Comandos:
  play      (por defecto) Abre el panel y el audio en tiempo real
  render    Renderiza compases de un patrón a un WAV estéreo f32 (sin audio ni pantalla)
  presets   Lista los kits de fábrica y de usuario
  devices   Lista dispositivos de salida de audio y puertos MIDI de entrada
```

## `sinte-drums play`

Mismas opciones que `sinte play`: `--midi-port`, `--no-midi`, `--metrics-interval` y `--screenshot` (smoke).

## `sinte-drums render <SALIDA.wav>`

| Opción | Tipo | Rango | Defecto |
|--------|------|-------|---------|
| `--preset <NOMBRE\|RUTA>` | string | kit de fábrica, de usuario o ruta a un `.json` | `Init` |
| `--pattern` | u8 | 1..=16 | el `pattern` del kit |
| `--bars` | u32 | ≥ 1 y duración ≤ 60 s | 1 |
| `--tempo` | f32 | 40..=300 | el del kit |
| `--swing` | f32 | 50..=75 (%) | el del kit |
| `--tail` | f32 | 0..=30 s | 1.0 |
| `--sample-rate` | u32 | 44100 \| 48000 \| 88200 \| 96000 | 48000 |
| `--force` | flag | — | false (no sobrescribe) |

- Duración = `bars · 16 · F / sr + tail` (F según [research.md R4](../research.md)). Si
  `bars · 16 · F / sr > 60 s`, sale con el código 2 y el mensaje
  `los compases pedidos duran X s; el máximo es 60 s`.
- El secuenciador arranca en el frame 0 y corre `bars` compases. Después solo suenan las colas.
- Mismo kit, mismas opciones y misma frecuencia ⇒ mismos bytes (semilla fija).

| Código | Significado |
|--------|-------------|
| 0 | WAV escrito |
| 1 | error de E/S o de preset ilegible |
| 2 | uso inválido (rango, ruta, archivo existente sin `--force`, preset de otro instrumento) |

## `sinte-drums presets`

Una línea por kit: primero los de fábrica, en orden fijo, y después los de usuario, en orden alfabético.
Formato `fábrica  <nombre>` / `usuario  <nombre>`.
