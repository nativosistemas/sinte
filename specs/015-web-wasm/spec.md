# Feature Specification: Sinte Osc en el navegador (015)

**Feature**: `015-web-wasm` · **Creada**: 2026-12-14 · **Estado**: implementada (primera versión)

**Entrada**: pedido del usuario: «¿Se puede preparar para correr en WebAssembly?». Alcance acordado:
empezar por Sinte Osc en el navegador (audio, teclado en pantalla y de la computadora, MIDI si el
navegador lo permite, presets de fábrica y presets propios guardados en el navegador). Sinte Drums,
Sinte Studio y Sinte Sampler quedan como siguiente paso. Los programas de escritorio y el plugin no
cambian de comportamiento.

## Contexto

Hoy Sinte se usa instalando un programa en Linux, Windows o macOS, o como plugin en un DAW. Una versión
que se abra con un enlace, sin instalar nada, sirve para probar el sintetizador, enseñarlo y tocarlo en
equipos donde no se puede instalar software.

El motor (`sinte-core`) no hace E/S y ya compila para cualquier destino. El panel usa `egui`/`eframe`,
que funciona en el navegador sobre WebGL, y `cpal` tiene un backend de Web Audio. Lo que no existe en el
navegador es el sistema de archivos (los presets propios), los hilos del sistema (el monitor de
métricas) y `midir` tal como se usa en escritorio.

## Clarifications

### Session 2026-12-14

- Q: ¿Qué programa va primero? → A: Sinte Osc. Drums, Studio y Sampler quedan fuera de esta spec
  (ver «Fuera de alcance»).
- Q: ¿Dónde se guardan los presets propios? → A: en el almacenamiento del navegador (`localStorage`),
  con el mismo formato y los mismos límites que los archivos de escritorio.

## Escenarios de usuario y pruebas *(obligatorio)*

### Historia 1 - Abrir Sinte Osc en el navegador y tocarlo (Prioridad: P1)

Como músico, quiero abrir una página y tocar Sinte Osc con el ratón o con el teclado de la computadora,
sin instalar nada.

**Por qué esta prioridad**: sin esto no hay versión web.

**Prueba independiente**: se construye el sitio (`make web`), se sirve con un servidor estático, se
abre en un navegador, se pulsa «Empezar» y se toca la fila `A S D F…`.

**Escenarios de aceptación**:

1. **Dado** que abro la página, **entonces** veo una portada con el nombre del programa y un botón
   «Empezar»; no suena nada antes del clic.
2. **Dado** que pulso «Empezar», **entonces** se abre el mismo panel que en escritorio y la cabecera
   muestra la salida de audio con su frecuencia de muestreo.
3. **Dado** el panel abierto, **cuando** toco una nota con el ratón o con el teclado de la computadora,
   **entonces** suena; al soltarla termina con el release de la envolvente.
4. **Dado** el panel abierto, **cuando** muevo una perilla, **entonces** el sonido cambia como en
   escritorio.

### Historia 2 - Tocar con un teclado MIDI (Prioridad: P2)

Como músico, quiero conectar un teclado MIDI y tocar Sinte Osc en el navegador.

**Prueba independiente**: con un teclado MIDI conectado y el permiso concedido, las notas suenan y la
cabecera muestra el nombre del puerto.

**Escenarios de aceptación**:

1. **Dado** un navegador con Web MIDI, **cuando** pulso «Empezar», **entonces** el navegador pide
   permiso para usar MIDI (sin SysEx) y, si lo concedo, todas las entradas MIDI tocan el sinte.
2. **Dado** que conecto o desconecto un teclado con la página abierta, **entonces** la lista de
   entradas se actualiza sin recargar.
3. **Dado** un navegador sin Web MIDI o un permiso denegado, **entonces** el sinte sigue funcionando
   con el ratón y el teclado de la computadora, y la cabecera indica que no hay MIDI.

### Historia 3 - Presets en el navegador (Prioridad: P2)

Como músico, quiero cargar los presets de fábrica y guardar los míos en el navegador.

**Prueba independiente**: guardo un preset, recargo la página y lo vuelvo a cargar.

**Escenarios de aceptación**:

1. **Dado** el panel abierto, **entonces** la barra de presets ofrece los presets de fábrica.
2. **Dado** que guardo un preset con nombre, **cuando** recargo la página, **entonces** sigue en la
   lista y al cargarlo recupera el sonido.
3. **Dado** un navegador sin almacenamiento (modo privado estricto o almacenamiento lleno), **entonces**
   siguen disponibles los presets de fábrica y guardar muestra un error en lugar de fallar en silencio.

### Casos límite

- El navegador no tiene WebGL: la portada vuelve a mostrarse con el mensaje «Tu navegador no pudo abrir
  el panel (WebGL).».
- El navegador no tiene Web Audio o la salida falla: el panel se abre igual, con «Sin audio», como en
  escritorio (FR-013 de la spec 001).
- El navegador no admite WebAssembly o la página se abre desde `file://`: la portada lo explica.
- Un preset guardado en el almacenamiento está corrupto, es demasiado grande o tiene un nombre no
  válido: se ignora o se rechaza con los mismos errores que un archivo en escritorio.

## Requisitos *(obligatorio)*

### Requisitos funcionales

- **FR-1501**: Sinte Osc DEBE compilar para `wasm32-unknown-unknown` y correr en un navegador de
  escritorio actual (Chrome, Edge, Firefox, Safari) como sitio estático, sin servidor propio.
- **FR-1502**: el audio, el MIDI y el panel DEBEN arrancar dentro del clic en «Empezar», porque los
  navegadores no dejan sonar audio sin un gesto del usuario.
- **FR-1503**: el panel DEBE ser el mismo de escritorio (`SinteApp`): mismos módulos, perillas, tema,
  teclado en pantalla y teclado de la computadora.
- **FR-1504**: con Web MIDI disponible, la versión web DEBE pedir acceso sin SysEx, escuchar todas las
  entradas y actualizarlas al conectar o desconectar dispositivos.
- **FR-1505**: la cabecera DEBE mostrar la entrada MIDI (la primera y cuántas más hay) o que no hay MIDI.
- **FR-1506**: los presets de fábrica DEBEN estar disponibles.
- **FR-1507**: los presets propios DEBEN guardarse en `localStorage` bajo la clave
  `sinte-osc/presets/<nombre>`, con el mismo formato JSON, la misma validación de nombres y el mismo
  límite de 64 KiB que los archivos de escritorio (spec 005).
- **FR-1508**: sin almacenamiento disponible, la app DEBE seguir funcionando con los presets de fábrica.
- **FR-1509**: sin audio o sin MIDI, la app DEBE seguir abierta y avisar en la cabecera; sin WebGL, la
  portada DEBE explicar el problema.
- **FR-1510**: los programas de escritorio y el plugin NO DEBEN cambiar de comportamiento, y sus builds
  NO DEBEN ganar dependencias nuevas; todo lo del navegador se compila solo para `wasm32`.
- **FR-1511**: DEBE existir un comando (`make web`) que genere el sitio en `target/web`.
- **FR-1512**: el CI DEBE construir el sitio web en cada cambio y publicarlo como artefacto.
- **FR-1513**: el callback de audio en el navegador DEBE cumplir el Principio I igual que en escritorio.

### Fuera de alcance

- Sinte Drums y Sinte Studio en el navegador: el Studio usa hilos y archivos de proyecto; Drums es
  barato de portar pero se deja para una spec propia con sus presets.
- Sinte Sampler: necesita cargar WAV con el diálogo de archivos del navegador y un cargador sin hilos.
- El plugin CLAP/VST3 (no aplica en el navegador).
- `AudioWorklet` (audio en un hilo propio del navegador): exige `SharedArrayBuffer`, cabeceras COOP/COEP
  y Rust nightly para los atómicos de wasm (research R3).
- Instalación como PWA, uso sin conexión y render a WAV desde el navegador.
- Navegadores de móviles y tabletas: pueden funcionar, pero no se prueban en esta spec.

## Criterios de éxito *(obligatorio)*

- **SC-1501**: `make web` genera un sitio que, servido estáticamente, abre el panel y suena tras el clic.
- **SC-1502**: en un navegador simulado (Web Audio y Web MIDI falsos), una nota MIDI produce sonido y al
  soltarla vuelve el silencio.
- **SC-1503**: `make fmt lint test` sigue en verde y las pruebas existentes no cambian.
- **SC-1504**: el job `web` del CI construye el sitio y lo sube como artefacto.
- **SC-1505**: los builds nativos no compilan ningún crate nuevo de navegador (`wasm-bindgen`,
  `web-sys`, `js-sys`).
