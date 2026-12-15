# Feature Specification: Sinte Drums en el navegador (016)

**Feature**: `016-web-drums` · **Creada**: 2026-12-15 · **Estado**: implementada (primera versión)

**Entrada**: pedido del usuario: «¿Hay que hacer un CI de GitHub de WebAssembly? Y realizar los otros
software». El CI de WebAssembly ya existe (job `web`, spec 015); esta spec lleva al navegador el
siguiente programa, Sinte Drums, con el mismo enfoque que Sinte Osc. Sinte Sampler y Sinte Studio
tienen su propia spec después.

## Contexto

Desde la spec 015, Sinte Osc se abre en el navegador sin instalar nada. Sinte Drums (spec 009) es la caja
de ritmos: ocho instrumentos de síntesis, un secuenciador de 16 pasos con tempo y swing, kits de
fábrica y kits propios. Su motor (`DrumMachine`) vive en `sinte-core`, sin E/S, y su panel (`DrumsApp`)
en `sinte-gui`; no usa hilos propios ni archivos más allá de los kits. Es el programa más barato de
portar.

Con dos programas, el sitio web necesita una portada que los enlace y una carpeta por programa.

## Clarifications

### Session 2026-12-15

- Q: ¿Una página para todos o una por programa? → A: una por programa (`osc/`, `drums/`), con una
  portada en la raíz que las enlaza. Cada programa carga solo su propio `.wasm`.
- Q: ¿Dónde se guardan los kits propios? → A: en `localStorage`, bajo `sinte-drums/kits/<nombre>`,
  separados de los presets de Sinte Osc y con el mismo formato y límites que los archivos de escritorio.
- Q: ¿El secuenciador empieza encendido? → A: sí, como la app de escritorio (FR-918 de la spec 009).

## Escenarios de usuario y pruebas *(obligatorio)*

### Historia 1 - Abrir Sinte Drums en el navegador y tocar un patrón (Prioridad: P1)

Como músico, quiero abrir una página y hacer sonar un patrón de Sinte Drums sin instalar nada.

**Por qué esta prioridad**: sin esto no hay caja de ritmos en la web.

**Prueba independiente**: `make web`, servir `target/web`, abrir `drums/`, pulsar «Empezar» y luego la
barra espaciadora.

**Escenarios de aceptación**:

1. **Dado** que abro la portada del sitio, **entonces** veo Sinte Osc y Sinte Drums, cada uno con su
   icono y una línea que dice qué es.
2. **Dado** que abro Sinte Drums, **entonces** veo su portada con el botón «Empezar»; no suena nada antes
   del clic.
3. **Dado** que pulso «Empezar», **entonces** se abre el mismo panel que en escritorio, con el
   secuenciador encendido y la salida de audio en la cabecera.
4. **Dado** el panel abierto, **cuando** pulso PLAY o la barra espaciadora, **entonces** suena el patrón
   al tempo y swing del panel; al pulsar STOP se detiene.
5. **Dado** el panel abierto, **cuando** pulso `A S D F G H J K` o un pad, **entonces** suena ese
   instrumento al momento.
6. **Dado** el panel abierto, **cuando** marco o desmarco pasos y muevo perillas, **entonces** el patrón y
   el sonido cambian como en escritorio.

### Historia 2 - Tocar con MIDI (Prioridad: P2)

Como músico, quiero disparar los instrumentos con un controlador MIDI en el navegador.

**Prueba independiente**: con un controlador MIDI conectado y el permiso concedido, las notas General
MIDI de percusión disparan los instrumentos y la cabecera muestra el puerto.

**Escenarios de aceptación**:

1. **Dado** un navegador con Web MIDI, **cuando** pulso «Empezar», **entonces** el navegador pide permiso
   (sin SysEx) y, si lo concedo, todas las entradas disparan la caja.
2. **Dado** un navegador sin Web MIDI o un permiso denegado, **entonces** la caja sigue funcionando con el
   ratón y el teclado de la computadora, y la cabecera indica que no hay MIDI.

### Historia 3 - Kits en el navegador (Prioridad: P2)

Como músico, quiero cargar los kits de fábrica y guardar los míos en el navegador.

**Prueba independiente**: guardo un kit, recargo la página y lo vuelvo a cargar.

**Escenarios de aceptación**:

1. **Dado** el panel abierto, **entonces** la barra de kits ofrece los kits de fábrica.
2. **Dado** que guardo un kit con nombre, **cuando** recargo la página, **entonces** sigue en la lista y
   al cargarlo recupera patrón, tempo y sonidos.
3. **Dado** que tengo presets guardados en Sinte Osc, **entonces** no aparecen en la lista de kits, y al
   revés.

### Casos límite

- Sin WebGL, sin Web Audio, sin WebAssembly o desde `file://`: igual que Sinte Osc (spec 015).
- Sin almacenamiento: solo kits de fábrica; guardar muestra el error.
- Un kit guardado está corrupto, es demasiado grande o tiene un nombre no válido: se ignora o se
  rechaza con los mismos errores que un archivo en escritorio.
- Pestaña en segundo plano: el navegador puede frenar la página y el patrón puede cortarse (mismo
  riesgo que Sinte Osc, spec 015).

## Requisitos *(obligatorio)*

### Requisitos funcionales

- **FR-1601**: Sinte Drums DEBE compilar para `wasm32-unknown-unknown` (binario `sinte-drums-web`) y
  correr como sitio estático en los mismos navegadores que Sinte Osc.
- **FR-1602**: el panel DEBE ser el mismo de escritorio (`DrumsApp`), sin transporte del anfitrión y con
  el secuenciador encendido al empezar.
- **FR-1603**: audio, MIDI y panel DEBEN arrancar dentro del clic en «Empezar», con el mismo audio
  (`StreamRequest::WEB`) y el mismo Web MIDI que Sinte Osc; la cabecera muestra la entrada MIDI como
  en FR-1505.
- **FR-1604**: los kits propios DEBEN guardarse en `localStorage` bajo `sinte-drums/kits/<nombre>`, con
  el mismo formato JSON, validación de nombres y límite de tamaño que los archivos de escritorio; los
  kits de fábrica DEBEN estar disponibles siempre.
- **FR-1605**: el sitio DEBE tener una portada (`index.html`) que enlace cada programa, y cada programa
  su carpeta (`osc/`, `drums/`) con su página, su módulo, su `.wasm` y su icono. Sinte Osc pasa de la
  raíz a `osc/` (cambia el lugar de FR-1511, no su comando).
- **FR-1606**: el job `web` del CI DEBE compilar y comprobar con clippy los dos binarios web, construir el
  sitio y publicar como artefactos el sitio entero (`sinte-web`) y cada programa (`sinte-osc-web`,
  `sinte-drums-web`).
- **FR-1607**: los programas de escritorio y el plugin NO DEBEN cambiar de comportamiento ni ganar
  dependencias. El único cambio en `sinte-gui` es que `DrumsApp` gana `set_midi_port`, como `SinteApp`.
- **FR-1608**: el callback de audio en el navegador DEBE cumplir el Principio I igual que en escritorio.

### Fuera de alcance

- Sinte Sampler y Sinte Studio en el navegador (specs propias, después).
- Exportar el patrón a WAV o a MIDI desde el navegador.
- Sincronizar el tempo con un reloj MIDI externo (tampoco existe en escritorio).
- El plugin CLAP/VST3, `AudioWorklet`, PWA y móviles (como en la spec 015).

## Criterios de éxito *(obligatorio)*

- **SC-1601**: `make web` genera la portada y las carpetas `osc/` y `drums/`; servida estáticamente,
  Sinte Drums abre el panel y suena tras el clic.
- **SC-1602**: `make fmt lint test` sigue en verde y las pruebas existentes no cambian.
- **SC-1603**: el job `web` del CI pasa y publica los artefactos `sinte-web`, `sinte-osc-web` y
  `sinte-drums-web`.
- **SC-1604**: los builds nativos no compilan ningún crate nuevo.
