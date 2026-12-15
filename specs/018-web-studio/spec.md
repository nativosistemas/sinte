# Feature Specification: Sinte Studio en el navegador (018)

**Feature**: `018-web-studio` · **Creada**: 2026-12-15 · **Estado**: implementada (primera versión)

**Entrada**: pedido del usuario: «¿Hay que hacer un CI de GitHub de WebAssembly? Y realizar los otros
software». Después de Sinte Osc (spec 015), Sinte Drums (spec 016) y Sinte Sampler (spec 017), esta spec
lleva Sinte Studio (specs 010, 011 y 014) al navegador.

## Contexto

Sinte Studio graba hasta ocho pistas (SINTE, DRUMS, SAMPLER) en clips, las mezcla y exporta la canción
a WAV. En escritorio sus proyectos son archivos `.json` en `<presets>/projects/`, cada pista usa los
presets y kits del directorio de presets, y EXPORT escribe `<proyecto>.wav` junto al proyecto desde un
hilo aparte.

En el navegador no hay directorio, ni archivos, ni hilos. Sí hay `localStorage` (ya lo usan los presets
de los otros programas web), la API de archivos para los WAV de las pistas SAMPLER (spec 017) y la
descarga de un archivo generado por la página.

## Clarifications

### Session 2026-12-15

- Q: ¿Dónde se guardan los proyectos? → A: en `localStorage`, clave `sinte-studio/projects/<nombre>`,
  con el mismo formato, validación y límite (`MAX_PROJECT_BYTES`) que en disco.
- Q: ¿Qué presets y kits usan las pistas? → A: los de los otros programas web (mismas claves), como en
  escritorio, donde comparten el directorio de presets.
- Q: ¿Qué hace EXPORT? → A: renderiza la canción con el mismo motor que en escritorio (48 kHz, 2 s de
  cola, semilla fija) y descarga `<proyecto>.wav`. Sin hilos, el render corre en la página: el panel
  espera mientras tanto. El WAV se arma en memoria, así que la canción más la cola puede durar como
  mucho `WEB_EXPORT_MAX_SECONDS` (300 s).
- Q: ¿Y los WAV de las pistas SAMPLER? → A: como en Sinte Sampler web (spec 017): LOAD o soltar el
  archivo en el panel EDIT de la pista; solo viven en la sesión. Un proyecto guardado recuerda el nombre
  del sample; al reabrirlo en otra sesión la pista queda en silencio con «sample que falta» hasta volver
  a cargarlo. La exportación usa los samples que las pistas tienen cargados.

## Escenarios de usuario y pruebas *(obligatorio)*

### Historia 1 - Hacer una canción en el navegador (Prioridad: P1)

Como músico, quiero abrir Sinte Studio en una página, crear pistas, grabar clips y oírlos.

**Prueba independiente**: `make web`, servir `target/web`, abrir `studio/`, pulsar «Empezar», añadir
una pista SINTE, grabar unas notas con el teclado y reproducir.

**Escenarios de aceptación**:

1. **Dado** que abro la portada del sitio, **entonces** veo Sinte Studio junto a los otros programas.
2. **Dado** que pulso «Empezar», **entonces** se abre el mismo estudio que en escritorio, vacío.
3. **Dado** el estudio, **cuando** añado pistas SINTE, DRUMS y SAMPLER y entro en su vista EDIT,
   **entonces** veo el mismo panel que en escritorio, con sus presets o kits de fábrica y los míos.
4. **Dado** una pista SAMPLER en EDIT, **cuando** pulso LOAD o suelto un WAV, **entonces** se carga como
   en Sinte Sampler web.
5. **Dado** clips grabados, **cuando** pulso PLAY, **entonces** suenan con la mezcla del MIXER.

### Historia 2 - Guardar y abrir proyectos (Prioridad: P1)

**Escenarios de aceptación**:

1. **Dado** un proyecto con clips, **cuando** lo guardo con SAVE, **entonces** aparece en la lista de
   proyectos tras recargar la página y se abre igual (pistas, clips, mezcla, tempo).
2. **Dado** un proyecto con pistas SAMPLER guardado en otra sesión, **cuando** lo abro, **entonces** esas
   pistas indican que falta el sample y el resto suena; al cargar el WAV vuelve a sonar.

### Historia 3 - Exportar a WAV (Prioridad: P2)

**Escenarios de aceptación**:

1. **Dado** un proyecto guardado con clips, **cuando** pulso EXPORT, **entonces** el navegador descarga
   `<proyecto>.wav` (48 kHz, estéreo) y la barra muestra «Descargado …».
2. **Dado** un proyecto sin guardar o sin clips, **entonces** la barra lo dice, como en escritorio.
3. **Dado** una canción de más de 5 minutos con la cola, **entonces** la barra dice que pasa del máximo
   y no se descarga nada.

### Historia 4 - Tocar con MIDI (Prioridad: P2)

Igual que en Sinte Osc (spec 015, FR-1505): todas las entradas Web MIDI tocan la pista seleccionada.

### Casos límite

- Sin WebGL, sin Web Audio, sin WebAssembly o desde `file://`: igual que Sinte Osc (spec 015).
- Navegador sin `localStorage`: el estudio funciona, pero no lista ni guarda proyectos ni presets.
- `localStorage` lleno: SAVE muestra el error del navegador y el proyecto sigue abierto.
- Un proyecto de escritorio con samples por ruta, abierto en el navegador (o al revés): sample que falta.
- El navegador bloquea la descarga: la barra muestra el error.

## Requisitos *(obligatorio)*

### Requisitos funcionales

- **FR-1801**: Sinte Studio DEBE compilar para `wasm32-unknown-unknown` (binario `sinte-studio-web`) y
  correr como sitio estático en los mismos navegadores que Sinte Osc, en la carpeta `studio/`.
- **FR-1802**: el panel DEBE ser el mismo de escritorio (`StudioApp`), con sus editores incrustados.
- **FR-1803**: los proyectos DEBEN guardarse en `localStorage` bajo `sinte-studio/projects/<nombre>`,
  con el mismo formato, validación y límite que en disco, separados de los presets y kits.
- **FR-1804**: las pistas SINTE, DRUMS y SAMPLER DEBEN usar los presets y kits de usuario de los otros
  programas web (`sinte-osc/presets/`, `sinte-drums/kits/`, `sinte-sampler/presets/`).
- **FR-1805**: los paneles SAMPLER del estudio DEBEN cargar WAV como Sinte Sampler web (spec 017,
  FR-1703 a FR-1705), cada pista en su propio cargador.
- **FR-1806**: EXPORT DEBE descargar `<proyecto>.wav` (nombre sin separadores ni caracteres de control)
  con el mismo render que en escritorio: 48 kHz, f32 estéreo, `WEB_EXPORT_TAIL_SECONDS` de cola, semilla
  fija y los samples que tienen cargados las pistas. Con más de `WEB_EXPORT_MAX_SECONDS` (canción + cola)
  DEBE negarse con un mensaje.
- **FR-1807**: sin hilos, EXPORT DEBE renderizar en el hilo de la página; con hilos (escritorio) sigue
  en uno aparte.
- **FR-1808**: el job `web` del CI DEBE construir y comprobar con clippy el binario nuevo y publicar el
  artefacto `sinte-studio-web`.
- **FR-1809**: los programas de escritorio y el plugin NO DEBEN cambiar de comportamiento. Cambios
  permitidos fuera de `sinte-web`: el render del estudio pasa de `sinte-app` a
  `sinte_preset::studio::render` (sin cambiar su salida); `ProjectLibrary` admite un almacén de texto;
  `StudioContext` recibe `StudioLibraries`, un `Exporter` que solo recibe el proyecto y el gancho
  opcional `browser_files` (`None` en escritorio); `StudioApp::set_midi_port`.
- **FR-1810**: el callback de audio DEBE cumplir el Principio I; los samples retirados por el motor se
  liberan fuera de él (cada frame, para los ocho cargadores).

### Fuera de alcance

- Guardar los WAV de las pistas SAMPLER en el navegador (IndexedDB) o exportar el proyecto con ellos.
- Render en segundo plano (Web Worker) o exportaciones de más de 5 minutos.
- Importar o exportar el `.json` del proyecto como archivo.
- Plugin CLAP/VST3, `AudioWorklet`, PWA y móviles (como en la spec 015).

## Criterios de éxito *(obligatorio)*

- **SC-1801**: `make web` genera además `studio/`; servida estáticamente, Sinte Studio graba, reproduce,
  guarda y abre proyectos, y EXPORT descarga el WAV.
- **SC-1802**: `make fmt lint test` sigue en verde; las pruebas del render de escritorio pasan sin
  cambiar lo que comprueban.
- **SC-1803**: el job `web` del CI pasa y publica `sinte-studio-web`.
- **SC-1804**: los builds nativos no ganan dependencias nuevas de terceros.
