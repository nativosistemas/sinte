# Contract: Línea de comandos `sinte-voz`

Mismas opciones globales, códigos de salida y convenciones que `sinte`
([001/contracts/cli.md](../../001-single-oscillator-synth/contracts/cli.md)).

```text
sinte-voz [OPCIONES GLOBALES] [COMANDO]

Comandos:
  play      (por defecto) Abre el panel y el audio en tiempo real
  render    Renderiza una partitura con letra a un WAV estéreo f32 (sin audio ni pantalla)
  phonemes  Muestra cómo se silabea y pronuncia una letra (o una partitura)
  presets   Lista los presets de fábrica y de usuario
  devices   Lista dispositivos de salida de audio y puertos MIDI de entrada
```

## `sinte-voz play`

Mismas opciones que `sinte play`: `--midi-port`, `--no-midi`, `--metrics-interval` y `--screenshot`
(smoke). Además:

| Opción | Efecto |
|--------|--------|
| `--preset <NOMBRE\|RUTA>` | voz inicial (por defecto `Init`) |
| `--lyric <TEXTO>` | letra inicial |

## `sinte-voz render <PARTITURA.json> <SALIDA.wav>`

| Opción | Tipo | Rango | Defecto |
|--------|------|-------|---------|
| `--preset <NOMBRE\|RUTA>` | string | reemplaza el `sound` de la partitura | — |
| `--dialect` | `neutro` \| `rioplatense` | reemplaza el de la partitura | — |
| `--tail` | f32 | 0..=30 s | 2.0 |
| `--sample-rate` | u32 | 44100 \| 48000 \| 88200 \| 96000 | 48000 |
| `--force` | flag | — | false (no sobrescribe) |

- La partitura se convierte en un proyecto de una pista VOZ y se renderiza con
  `sinte_preset::studio::render` (research R10). El WAV dura hasta el final del compás de la
  última nota (el clip ocupa compases enteros, como en el estudio) más `--tail`.
- La salida estándar informa los avisos de la letra (`LyricWarning`), uno por línea.
- La misma partitura con las mismas opciones produce los mismos bytes (SC-2205).

| Código | Significado |
|--------|-------------|
| 0 | WAV escrito (aunque haya avisos) |
| 1 | error de E/S, partitura ilegible, letra inválida (mensaje de `LyricError`) |
| 2 | uso inválido (rango, archivo existente sin `--force`, preset de otro instrumento) |

## `sinte-voz phonemes <LETRA | --score PARTITURA.json>`

Con una letra, una línea por palabra:

```text
$ sinte-voz phonemes "canción de cuna" --dialect rioplatense
canción   can·ción    k a n · s j o n
de        de          ð e
cuna      cu·na       k u · n a
```

Con `--score`, una línea por nota, con su sílaba y sus fonemas (`—` si canta VOWEL y `~` si es
melisma), y al final los avisos. Código 0 si la letra es válida y 1 si no.

## `sinte-voz presets`

Igual que `sinte-sampler presets`: `fábrica  <nombre>` / `usuario  <nombre>`.

## `sinte-studio`

Sin opciones nuevas. `sinte-studio render` acepta proyectos con pistas `voz`.
