# Sinte

Cinco programas de música escritos en Rust, más un plugin para DAW:

| Programa | Binario | Qué es |
|----------|---------|--------|
| **Sinte Osc** | `sinte-osc` | Sintetizador de un oscilador: filtro, LFO, efectos y presets |
| **Sinte Drums** | `sinte-drums` | Caja de ritmos de síntesis con secuenciador de 16 pasos |
| **Sinte Sampler** | `sinte-sampler` | Sampler: carga un WAV y tócalo por todo el teclado, con ADSR, filtro y efectos |
| **Sinte Voz** | `sinte-voz` | Voz cantada: escribe una letra en español y cántala sobre una melodía, por síntesis de formantes |
| **Sinte Studio** | `sinte-studio` | Estudio: toca en vivo pistas de Sinte, Sinte Drums, Sinte Sampler y Sinte Voz, grábalas y exporta a WAV |
| **Plugins** | `Sinte.clap`, `Sinte.vst3` | «Sinte», «Sinte Drums» y «Sinte Sampler» dentro de un DAW |
| **Sinte web** | `sinte-osc-web`, `sinte-drums-web`, `sinte-sampler-web`, `sinte-studio-web`, `sinte-voz-web` | Sinte Osc, Drums, Sampler, Studio y Voz en el navegador, con WebAssembly ([ver abajo](#sinte-en-el-navegador)) |

## Descargar

En [Releases](../../releases) hay un paquete por sistema, con Sinte Osc, Drums, Studio y Voz (cada uno con su
icono), los plugins y un `LEEME.txt` con las instrucciones:

| Archivo | Sistema |
|---------|---------|
| `Sinte-X.Y.Z-Windows-x64.zip` | Windows 10/11: una carpeta por programa, sin instalación |
| `Sinte-X.Y.Z-Linux-x64.tar.gz` | Linux x86_64 (glibc 2.35+): `./install.sh` los añade al menú de aplicaciones |
| `Sinte-X.Y.Z-macOS-AppleSilicon.zip` | macOS con chip M1 o posterior |
| `SHA256SUMS.txt` | Huellas para comprobar las descargas |

`make package` genera el paquete del sistema actual en `dist/` y `make windows`, el de Windows
desde Linux. Para publicar una versión: sube `version` en `Cargo.toml` y crea el tag `vX.Y.Z`.

## Sinte Osc

Sintetizador de **un oscilador** escrito en Rust, desarrollado con **Spec-Driven Development**
([GitHub Spec Kit](https://github.com/github/spec-kit)). El panel sigue el flujo de señal
(OSCILLATOR → FILTER → OUTPUT, con LFO y envolventes bajo lo que modulan, y después los efectos),
con un único tema oscuro y controles uniformes.

![GUI](docs/gui.png)

### Características

- Formas de onda: seno, triángulo, cuadrada, pulso de ancho variable (PW 5–50 %), sierra (con antialiasing
  PolyBLEP), ruido y **sierra + pulso a la vez** (como los interruptores del Juno; el pulso sigue a PW y PWM).
- Estilo Juno ([spec 012](specs/012-juno-sub-pwm-chorus/spec.md)): **SUB** (cuadrada una octava abajo, mezclable),
  **PWM** (el LFO modula el ancho del pulso) y **CHORUS** estéreo con modos I, II e I+II.
- **PLUCK**, cuerda pulsada Karplus-Strong ([spec 021](specs/021-plucked-string/spec.md)): cada nota pulsa
  una cuerda que suena y se apaga sola, como una guitarra. TONE va de cuerda oscura y corta a brillante y
  larga; el preset «Acoustic Guitar» es un buen punto de partida.
- Controles: COARSE (±24 st), FINE (±100 ct), DETUNE estéreo, PHASE OFS, ST PHASE, PHASE RAND,
  INVERT, PAN, VOLUME y envolvente ADSR (ATTACK 5 ms – 5 s, DECAY 5 ms – 5 s, SUSTAIN 0–100 %,
  RELEASE 30 ms – 5 s, con gráfico de la curva); todos suavizados (sin zipper noise).
- Filtro resonante de 12 dB/oct (SVF): modos LP / BP / HP, CUTOFF (20 Hz – 20 kHz), RESO,
  ENV AMT (±8 octavas), KEY TRK y envolvente ADSR propia, con curva de respuesta en el panel.
- LFO global (0,05–20 Hz; SIN, TRI, SQR, SAW, S&H) hacia VIBRATO (±200 cents), TREMOLO, el corte del
  filtro (±4 octavas) y el ancho del pulso (PWM); su fase se reinicia al empezar a tocar desde silencio.
- Efectos: CHORUS estilo Juno (OFF / I / II / I+II), DELAY estéreo (10 ms – 2 s, realimentación con paso bajo, desliz tipo cinta) y REVERB tipo Freeverb
  (SIZE, DAMP), en serie y en modo envío (`seco + MIX · húmedo`); las colas siguen al soltar las notas y con MIX a 0
  no hay coste ni cambio en el sonido.
- Presets: 10 de fábrica (Init, Pluck Bass, Acid Line, Wobble, Warm Pad, Vibrato Lead, Tremolo Keys,
  Random Bleeps, Juno Strings, Acoustic Guitar) y de usuario en JSON legible (barra PRESET: ◀ ▶, desplegable, SAVE; `*` = modificado).
  Directorio: `~/.config/sinte/presets` (Linux), `%APPDATA%\sinte\presets` (Windows),
  `~/Library/Application Support/sinte/presets` (macOS) o `SINTE_PRESET_DIR`.
- Polifónico (8 voces, cada una con su envolvente y su filtro; robo de la voz más antigua) o MONO con
  prioridad a la última nota y legato; pad de notas en pantalla, teclado del ordenador y MIDI.
  En POLY, HOLD retiene acordes: cada nota tocada se queda sonando y al volver a tocarla se apaga.
- Panel con medidor de nivel de salida estéreo, lectura numérica permanente en cada control, estado de
  audio / MIDI / carga DSP en la cabecera y teclado en pantalla de tres octavas rotulado con las teclas
  del ordenador.
- Plugin de instrumento **CLAP** y **VST3**: Sinte dentro de un DAW, con su panel, automatización de los
  40 parámetros y el sonido guardado en el proyecto.
- Render offline determinista a WAV (`sinte-osc render`).
- Logs estructurados (texto o JSON) y métricas del motor (carga DSP, xruns, eventos descartados).

### Uso rápido

```bash
cargo run --release -p sinte-app
```

Notas: **teclado en pantalla** (tres octavas: clic/toque para tocar, arrastrar para glissando,
botones `−`/`+` para la octava, **HOLD** o `espacio` para que la nota siga sonando al soltar) o teclas
`A W S E D F T G Y H U J K O L` = piano (`A` = C4), `Z`/`X` = octava.
Controles: arrastre vertical, `Shift` = fino, rueda, doble clic o `Ctrl`/`Cmd` + clic = valor por defecto.

```bash
cargo run --release -p sinte-app -- render --note 69 --waveform saw --detune 20 a4.wav
```

```bash
cargo run --release -p sinte-app -- render --note 45 --waveform saw --cutoff 400 --resonance 0.6 --filter-env-amount 0.5 bajo.wav
```

```bash
cargo run --release -p sinte-app -- render --note 33 --waveform saw --seconds 4 --cutoff 200 --resonance 0.7 --lfo-filter 0.6 --lfo-rate 3 wobble.wav
```

```bash
cargo run --release -p sinte-app -- render --note 33 --waveform saw --sub 0.8 --cutoff 500 --chorus 1 sub-bass.wav
cargo run --release -p sinte-app -- render --note 57 --waveform pulse --pw 0.4 --lfo-pwm 0.7 --lfo-rate 0.6 --chorus 2 cuerdas.wav
```

```bash
cargo run --release -p sinte-app -- presets
cargo run --release -p sinte-app -- render --note 40 --preset "Pluck Bass" pluck.wav
cargo run --release -p sinte-app -- render --note 57 --seconds 2 --tail 4 --preset "Warm Pad" pad.wav
```

```bash
cargo run -p sinte-app -- --log-format json play --metrics-interval 2
```

Linux necesita: `libasound2-dev pkg-config libxkbcommon-dev libgl1-mesa-dev libx11-dev libxcursor-dev libxrandr-dev libxi-dev libwayland-dev`.

## Dentro de un DAW (CLAP / VST3)

El DAW pone las pistas, la secuenciación, la automatización y la mezcla; Sinte, el sonido y su panel.

```bash
make plugin
```

Genera `target/plugins/Sinte.clap` y `target/plugins/Sinte.vst3` (necesita un compilador de C++ para la
parte VST3; `cargo build -p sinte-plugin --no-default-features` compila solo CLAP).

```bash
make plugin-install
```

Los copia a `~/.clap` y `~/.vst3` (Linux). En Windows: `%COMMONPROGRAMFILES%\CLAP` y
`%COMMONPROGRAMFILES%\VST3`; en macOS: `~/Library/Audio/Plug-Ins/CLAP` y `~/Library/Audio/Plug-Ins/VST3`.
Después, vuelve a escanear plugins en el DAW y añade «Sinte» a una pista de instrumento.

- Notas exactas a la muestra desde los clips del DAW; el teclado en pantalla del panel también suena.
- Los 40 parámetros son automatizables y muestran su valor con unidad; los continuos se automatizan con la
  misma curva que su perilla. Mover una perilla del panel se graba como un gesto de automatización.
- El proyecto guarda el sonido de cada instancia (mismo JSON que los presets). Los presets de usuario son
  los mismos que en la aplicación.
- Fuera de alcance por ahora: sincronía con el tempo, velocidad de nota, pitch bend, MPE, AU y LV2.

Probado con un anfitrión CLAP de pruebas en proceso y con el editor incrustado en X11 (Linux). Falta la
prueba manual en un DAW y en Windows / macOS ([tareas](specs/008-plugin-clap-vst3/tasks.md)).

## Sinte Drums: caja de ritmos

Segundo instrumento del workspace (spec 009): una caja de ritmos de **síntesis pura**, sin samples,
con un secuenciador de 16 pasos exacto a la muestra y el mismo tema, rejilla y widgets que Sinte.

- 8 pistas sintetizadas: KICK, SNARE, CLAP, CL HAT, OP HAT (el cerrado corta al abierto), LO TOM, HI
  TOM y RIM SHOT, cada una con sus controles (TUNE, DECAY, PUNCH, SNAPPY, TONE…), LEVEL, PAN, MUTE y SOLO.
- Secuenciador de 16 pasos × 8 pistas, pasos apagado / normal / acento, TEMPO 40–300 BPM, SWING 50–75 %,
  ACCENT y un banco de 16 patrones. El cambio de patrón entra al final del compás. CLEAR, COPY y PASTE.
  Temporización sin deriva: 0 frames de error en 10 minutos.
- MIDI con el mapa General MIDI de percusión (36 kick, 38 snare, 39 clap, 42/46 hats, 45/50 toms, 37 rim).
  La velocidad cambia el nivel del golpe y las notas 12–27 (C0–D#1) eligen los patrones 1–16.
- Kits en JSON legible (`sinte-drums-kit`), en la subcarpeta `drums/` del directorio de presets, con 5
  kits de fábrica: Init, 808 Basic, Boom Bap, House y Electro.
- Plugin «Sinte Drums» en el mismo `Sinte.clap` / `Sinte.vst3`. Sigue el tempo y el transporte del DAW,
  y SEQ empieza apagado para poder tocarlo solo con clips MIDI.

```bash
cargo run --release -p sinte-app --bin sinte-drums
```

Rejilla con el ratón, `A S D F G H J K` = las 8 pistas y `espacio` = PLAY/STOP.

```bash
cargo run --release -p sinte-app --bin sinte-drums -- render --preset "808 Basic" --bars 4 808.wav
```

```bash
cargo run --release -p sinte-app --bin sinte-drums -- render --preset House --tempo 124 --swing 58 --pattern 2 house.wav
```

## Sinte Sampler

Tercer instrumento (spec 014): carga **un** sample WAV y lo toca en todo el teclado, con el mismo tema y
los mismos widgets que Sinte.

- Formatos: WAV PCM entero de 16, 24 o 32 bits y WAV de coma flotante de 32 bits, mono o estéreo, de
  8 kHz a 192 kHz. Límites: 60 s y 64 MiB. Un archivo dañado o fuera de límites se rechaza con el motivo
  en español y el sample anterior sigue cargado.
- Carga con **LOAD** (diálogo de archivo) o arrastrando el WAV a la ventana. La carga ocurre fuera del
  hilo de audio y cambiar de sample nunca corta el audio (fundido de declick).
- ROOT, TRANSPOSE y FINE; START / END; modo ONE-SHOT o LOOP con LOOP START / LOOP END y XFADE (fundido del bucle);
  hasta 8 voces con robo de voces; velocidad (VELOCITY), ADSR, filtro con su envolvente y los efectos
  de Sinte (chorus, delay, reverb).
- Presets en JSON (`sinte-sampler-preset`) en la subcarpeta `sampler/` del directorio de presets. Guardan
  la ruta del sample, no el audio. Si el sample falta, el preset se carga en silencio y lo avisa. 4 presets
  de fábrica con sus samples incluidos en el binario: Init, Pluck, Warm Pad y Sub Bass.
- Plugin «Sinte Sampler» en el mismo `Sinte.clap` / `Sinte.vst3`; el proyecto del DAW guarda la ruta del
  sample. Pista **SAMPLER** en Sinte Studio.
- **Memoria**: el sample se guarda en memoria como `f32`. Un sample estéreo de 60 s a 192 kHz ocupa unos
  88 MiB; con 8 pistas SAMPLER en el Studio, el peor caso ronda 700 MiB.

```bash
make sampler-run                                  # abre el sampler
```

```bash
cargo run --release -p sinte-app --bin sinte-sampler -- play --sample mi-sonido.wav
```

```bash
cargo run --release -p sinte-app --bin sinte-sampler -- render --preset Pluck --note 60 pluck.wav
```

```bash
cargo run --release -p sinte-app --bin sinte-sampler -- render --sample mi-sonido.wav --note 48 --duration 2 grave.wav
```

`sinte-sampler presets` lista los presets de fábrica y de usuario.

## Sinte Voz: voz cantada

`sinte-voz` canta una letra en español sobre una melodía (spec 022), en la línea de Synthesizer V u
OpenUtau pero sin bancos de voz grabados: la voz sale de un modelo de la garganta (fuente glotal y
filtros de formantes), así que el programa es chico, determinista y funciona en tiempo real.

- **Letra**: se escribe tal cual se canta («can-ta y no llo-res»). El programa la separa en sílabas y
  la pronuncia con reglas del español; una sílaba por nota. `-` corta una palabra a mano, un `-` suelto
  alarga la sílaba anterior sobre la nota siguiente (melisma) y `_` une dos vocales en una nota.
- **Dialecto**: rioplatense por defecto («ll» e «y» como [ʒ], seseo) o neutro ([ʝ]).
- **Sonido**: TENSION y BREATH de la voz, FORMANT (más grave o más aguda de timbre), vocal por defecto,
  vibrato, portamento, sensibilidad a la velocidad, ADSR y los efectos de Sinte (chorus, delay, reverb).
  4 presets de fábrica: Init, Tenor, Soprano y Susurro.
- **En vivo**: escribe la letra en el panel y toca: cada nota canta la sílaba siguiente.
- **Partituras** en JSON (`sinte-voz-score`): letra, notas en negras, tempo, sonido y dialecto. Se
  renderizan a WAV sin audio ni pantalla, con el mismo motor que el estudio.
- Pista **VOZ** en Sinte Studio, con la letra en cada clip y las sílabas visibles en la línea de tiempo.
- **Límites**: solo español; una voz por pista (monofónica); suena sintética (como un vocoder de
  formantes, no como una voz grabada). Un segundo motor concatenativo queda para la spec 023.

```bash
make voz-run                                                   # abre el panel
cargo run --release -p sinte-app --bin sinte-voz -- play --lyric "can-ta y no llo-res"
cargo run --release -p sinte-app --bin sinte-voz -- render specs/022-sinte-voz/escucha/cielito.json cielito.wav
cargo run --release -p sinte-app --bin sinte-voz -- phonemes "yo me llamo"   # sílabas y fonemas
```

Una partitura mínima:

```json
{ "format": "sinte-voz-score", "version": 1, "name": "Hola", "tempo": 100,
  "sound": { "preset": "Tenor" }, "lyric": "o-la mun-do",
  "notes": [ { "note": 60, "start": 0, "length": 1 }, { "note": 62, "start": 1, "length": 1 },
             { "note": 64, "start": 2, "length": 1 }, { "note": 60, "start": 3, "length": 2 } ] }
```

`sinte-voz presets` lista los presets de fábrica y de usuario (subcarpeta `voz/` del directorio de
presets). Formatos y comandos: [specs/022-sinte-voz/contracts](specs/022-sinte-voz/contracts).

## Sinte Studio: tocar en vivo y grabar

`sinte-studio` junta pistas de Sinte, Sinte Drums, Sinte Sampler y Sinte Voz en un estudio pequeño (spec 010): tocas en vivo
la pista seleccionada (teclado del ordenador o MIDI), grabas lo que tocas como clips en una línea de
tiempo, mezclas y exportas la canción a WAV.

```bash
make studio-run                                   # abre el estudio
cargo run --release -p sinte-app --bin sinte-studio -- render mi-cancion.json mi-cancion.wav
```

- **+ SINTE / + DRUMS / + SAMPLER** añaden pistas (hasta 8); la última queda seleccionada y recibe lo que tocas.
- **REC** (`R`) graba en la pista seleccionada; **STOP** (`espacio`) crea el clip. Lo ya grabado
  sigue sonando mientras grabas encima. **METRO** activa el clic (nunca sale en la exportación).
- Los clips se arrastran (ajuste a la negra); **DUP** (`Ctrl+D`), **DEL** (`Supr`), **UNDO**
  (`Ctrl+Z`) y **REDO** (`Ctrl+Shift+Z`). Un clic en la regla mueve el cursor.
- **EDIT** abre el panel completo del instrumento de la pista (presets incluidos); en las pistas DRUMS
  el secuenciador de pasos sigue al transporte del estudio (SEQ empieza en ON; apágalo si solo
  quieres lo grabado).
- **SAVE / OPEN / NEW / EXPORT**: los proyectos (JSON) y sus WAV van a `<presets>/projects/`.

Graba notas, no audio: no hay pistas de micrófono ni plugins de terceros (fuera de alcance de la v1).

## Compilar para Windows desde Linux

```bash
rustup target add x86_64-pc-windows-gnullvm
```

```bash
make windows
```

Hace falta [llvm-mingw](https://github.com/mstorsjo/llvm-mingw/releases) (variante `ucrt`, x86_64) en el
`PATH` o descomprimido en `target/toolchains/`. El resultado queda en `dist/Sinte-X.Y.Z-Windows-x64/`
(una carpeta por programa, `Plugins/`, `LEEME.txt`, licencias y `SHA256SUMS`) y en
`dist/Sinte-X.Y.Z-Windows-x64.zip`. Cada `.exe` lleva su propio icono y sus datos de versión. El script enlaza todo de
forma estática y comprueba que cada binario tenga ASLR de alta entropía y DEP, y que no dependa de ninguna
DLL de la cadena de compilación. Los binarios oficiales de cada release se compilan en CI con MSVC.

## Sinte en el navegador

Sinte Osc (spec 015), Sinte Drums (spec 016), Sinte Sampler (spec 017), Sinte Studio (spec 018) y
Sinte Voz (spec 024) también corren en el navegador con WebAssembly, sin instalar nada: el mismo panel, el teclado de la
computadora, MIDI si el navegador lo permite, presets o kits propios y proyectos del estudio.

**Probarlo sin compilar**: el sitio se publica en GitHub Pages en cada push a `main` (spec 019), en
<https://nativosistemas.github.io/sinte/>. Requisito del repositorio, una vez: **Settings → Pages →
Source: «GitHub Actions»**; después el workflow **Pages** despliega solo (o a mano con **Run workflow**).

Requisitos, una vez:

```bash
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.130 --locked   # la versión de wasm-bindgen en Cargo.lock
```

Construir y abrir:

```bash
make web                                   # sitio estático en target/web: portada, osc/, drums/, sampler/, studio/ y voz/
python3 -m http.server -d target/web 8080  # cualquier servidor estático vale
```

Abre <http://localhost:8080>, elige un programa y pulsa **Empezar** (los navegadores solo dejan sonar
audio después de un clic). No funciona abriendo los `index.html` como archivo (`file://`). El CI publica
en cada PR el sitio entero como artefacto `sinte-web` y cada programa por separado (`sinte-osc-web`,
`sinte-drums-web`, `sinte-sampler-web`, `sinte-studio-web`, `sinte-voz-web`).

- **Navegadores**: Chrome, Edge, Firefox y Safari de escritorio actuales (hacen falta WebAssembly,
  WebGL y Web Audio).
- **MIDI**: con Web MIDI (Chrome, Edge, Firefox), el navegador pide permiso al empezar; todas las
  entradas tocan el programa y se pueden conectar o desconectar sin recargar. No se pide acceso a SysEx.
- **Presets y kits**: los de fábrica, más los tuyos, que se guardan en el almacenamiento del navegador
  (`localStorage`, claves `sinte-osc/presets/<nombre>`, `sinte-drums/kits/<nombre>`,
  `sinte-sampler/presets/<nombre>`, `sinte-voz/presets/<nombre>` y, para los proyectos del estudio, `sinte-studio/projects/<nombre>`).
  Las pistas del estudio usan los mismos presets y kits que los otros programas. Son del navegador y del sitio donde los guardaste: borrar los datos
  del sitio los borra.
- **Samples (Sinte Sampler)**: el botón LOAD abre el selector de archivos del navegador, o suelta un WAV
  sobre el panel. Se valida igual que en escritorio (64 MiB y 60 s como máximo). El archivo no sale del
  equipo y solo se recuerda mientras la página está abierta (los últimos 4): un preset propio guarda el
  nombre del sample, y al reabrir la página hay que volver a cargarlo (el panel lo muestra como que
  falta).
- **Exportar (Sinte Studio)**: EXPORT descarga la canción como WAV de 48 kHz con el nombre del
  proyecto. Se calcula en la página (el panel espera unos segundos y el audio en vivo puede cortarse
  mientras tanto) y se arma en memoria, así que la canción más 2 s de cola puede durar como mucho 5
  minutos.
- **Limitaciones**: sin el comando `render` de la línea de comandos; el audio se agenda desde la
  página, así que con la pestaña en segundo plano puede cortarse.

## Sinte con Claude (MCP)

`sinte-mcp` es un servidor [MCP](https://modelcontextprotocol.io) (spec 020): Claude u otro asistente
con MCP crea presets de Sinte Osc, kits de Sinte Drums, presets de Sinte Sampler y proyectos de Sinte
Studio, y los renderiza a WAV. Trabaja sobre archivos en una carpeta; no controla programas abiertos.

```bash
make mcp                       # target/release/sinte-mcp
```

- **Claude Code**: `claude mcp add sinte -- /ruta/a/sinte-mcp --dir /ruta/a/mi-carpeta`
- **Claude Desktop**: en `claude_desktop_config.json` (Configuración → Desarrollador → Editar
  configuración):

  ```json
  { "mcpServers": { "sinte": { "command": "/ruta/a/sinte-mcp", "args": ["--dir", "/ruta/a/mi-carpeta"] } } }
  ```

Sin `--dir` usa el directorio de presets de Sinte, así que lo que guarda aparece en los programas.

| Herramienta | Qué hace |
|-------------|----------|
| `list_files`, `list_parameters` | Qué hay en la carpeta y qué parámetros tiene cada programa |
| `osc_save_preset`, `osc_render` | Preset de Sinte Osc; tocar notas y guardar el WAV |
| `drums_save_kit`, `drums_render` | Kit con patrones de 16 pasos; tocar un patrón N compases |
| `sampler_save_preset`, `sampler_render` | Preset con un sample de fábrica o un `.wav` de `samples/` |
| `voz_save_preset`, `voz_save_score`, `voz_render` | Preset de Sinte Voz; partitura con letra (y cómo se reparten las sílabas); cantarla a WAV |
| `studio_save_project`, `studio_export` | Proyecto de hasta 8 pistas con clips; exportar la canción |

Escribe solo dentro de la carpeta (`drums/`, `sampler/`, `voz/`, `projects/`, `wav/`), no sobrescribe nada
sin `overwrite: true` y nunca borra archivos. Los renders duran como mucho 60 s (5 min para Studio).

## Arquitectura

```text
sinte-core   DSP puro (sin E/S): fase Q0.32, formas de onda, motor, parámetros, eventos, MIDI, métricas
   ▲    ▲      ▲
   │    │   sinte-preset   presets: JSON, fábrica, biblioteca en disco
   │    └──────────────┐
sinte-audio          sinte-gui
cpal + midir +       egui: tema + rejilla + widgets propios,
monitor (no-RT)      teclado → NoteSink
   ▲                    ▲         ▲
   ├──── sinte-app ─────┤         └── sinte-plugin   CLAP (clack) + VST3 (clap-wrapper):
   │ raíz de composición│              el DAW hace de backend de audio y de ventana
   │ CLI, logging, WAV  │
   └──── sinte-web ─────┘   raíz de composición del navegador (wasm32):
                            Web Audio, Web MIDI, presets y proyectos en localStorage
sinte-mcp   raíz de composición del servidor MCP: solo sinte-core + sinte-preset, stdio y archivos
```

Hilos: **GUI** (main) · **audio** (cpal, tiempo real) · **MIDI** (midir) · **monitor** (logs de métricas).
GUI/MIDI → audio: colas SPSC sin locks (`rtrb`), una por productor. Parámetros: atómicos.
El callback de audio no reserva memoria, no toma locks, no registra logs y no tiene caminos de panic.

## Desarrollo dirigido por especificaciones

| Artefacto | Ruta |
|-----------|------|
| Constitución (principios no negociables) | [.specify/memory/constitution.md](.specify/memory/constitution.md) |
| Especificación (qué y por qué) | [specs/001-single-oscillator-synth/spec.md](specs/001-single-oscillator-synth/spec.md) |
| Spec 002: filtro resonante | [specs/002-resonant-filter/spec.md](specs/002-resonant-filter/spec.md) |
| Spec 003: polifonía | [specs/003-polyphony/spec.md](specs/003-polyphony/spec.md) |
| Spec 004: LFO | [specs/004-lfo/spec.md](specs/004-lfo/spec.md) |
| Spec 005: presets | [specs/005-presets/spec.md](specs/005-presets/spec.md) |
| Spec 006: efectos | [specs/006-effects/spec.md](specs/006-effects/spec.md) |
| Spec 007: interfaz profesional y endurecimiento | [specs/007-pro-ui-hardening/spec.md](specs/007-pro-ui-hardening/spec.md) |
| Spec 008: plugin CLAP / VST3 | [specs/008-plugin-clap-vst3/spec.md](specs/008-plugin-clap-vst3/spec.md) |
| Spec 009: caja de ritmos «Sinte Drums» | [specs/009-sinte-drums/spec.md](specs/009-sinte-drums/spec.md) |
| Spec 010: estudio «Sinte Studio» | [specs/010-sinte-studio/spec.md](specs/010-sinte-studio/spec.md) |
| Spec 011: automatización en Sinte Studio | [specs/011-studio-automation/spec.md](specs/011-studio-automation/spec.md) |
| Spec 012: sub-oscilador, PWM y chorus | [specs/012-juno-sub-pwm-chorus/spec.md](specs/012-juno-sub-pwm-chorus/spec.md) |
| Spec 014: sampler «Sinte Sampler» | [specs/014-sinte-sampler/spec.md](specs/014-sinte-sampler/spec.md) |
| Spec 015: Sinte Osc en el navegador | [specs/015-web-wasm/spec.md](specs/015-web-wasm/spec.md) |
| Spec 016: Sinte Drums en el navegador | [specs/016-web-drums/spec.md](specs/016-web-drums/spec.md) |
| Spec 017: Sinte Sampler en el navegador | [specs/017-web-sampler/spec.md](specs/017-web-sampler/spec.md) |
| Spec 018: Sinte Studio en el navegador | [specs/018-web-studio/spec.md](specs/018-web-studio/spec.md) |
| Spec 024: Sinte Voz en el navegador | [specs/024-web-voz/spec.md](specs/024-web-voz/spec.md) |
| Spec 019: Sinte en el navegador publicado en GitHub Pages | [specs/019-web-pages/spec.md](specs/019-web-pages/spec.md) |
| Spec 020: servidor MCP para Osc, Drums, Sampler y Studio | [specs/020-mcp-server/spec.md](specs/020-mcp-server/spec.md) |
| Spec 022: voz cantada «Sinte Voz» | [specs/022-sinte-voz/spec.md](specs/022-sinte-voz/spec.md) |
| Plan técnico (decisiones de bajo nivel fijadas) | [specs/001-single-oscillator-synth/plan.md](specs/001-single-oscillator-synth/plan.md) |
| Investigación / modelo de datos / contratos | `research.md`, `data-model.md`, `contracts/` |
| Tareas | [specs/001-single-oscillator-synth/tasks.md](specs/001-single-oscillator-synth/tasks.md) |

Flujo para nuevas funcionalidades (p. ej. osciladores 2 y 3) con Claude Code en este directorio:
`/speckit-specify` → `/speckit-clarify` → `/speckit-plan` → `/speckit-tasks` → `/speckit-analyze` → `/speckit-implement`.

## Calidad y DevSecOps

| Gate | Local | CI |
|------|-------|----|
| Formato | `make fmt-check` | `fmt` |
| Lint (clippy pedantic, `-D warnings`) | `make lint` | `clippy` |
| Pirámide de tests (unit → integración/propiedades → e2e) | `make test` | `test` (Linux/Windows) |
| Cobertura core ≥ 85 % | `make cov` | `coverage` |
| Smoke de GUI (captura) | `make smoke` | `gui-smoke` (Xvfb) |
| Licencias, advisories, orígenes | `make deny` / `make audit` | `supply-chain` |
| Secretos | — | `secrets` (gitleaks) |
| Rendimiento (SC-002) | `make bench` | — |

Las releases (`v*.*.*`) publican binarios, SBOM CycloneDX, `SHA256SUMS` y attestation de procedencia.
Ver [SECURITY.md](SECURITY.md).

## Licencia

MIT o Apache-2.0, a tu elección: [LICENSE-MIT](LICENSE-MIT) y [LICENSE-APACHE](LICENSE-APACHE).
