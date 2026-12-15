# Feature Specification: Servidor MCP de Sinte (020)

**Feature**: `020-mcp-server` · **Creada**: 2026-12-15 · **Estado**: implementada (falta probarla con
Claude Desktop y Claude Code en un equipo real)

**Entrada**: pedido del usuario: un servidor MCP para Sinte que cubra los cuatro programas («Sí, los
cuatro»): Sinte Osc, Sinte Drums, Sinte Sampler y Sinte Studio. Primera etapa: trabajar sobre archivos.

## Contexto

MCP (Model Context Protocol) es un protocolo abierto para que un asistente (Claude Desktop, Claude
Code y otros) use un programa a través de **herramientas** con nombre y argumentos en JSON. El
asistente arranca el servidor como un proceso hijo y habla con él por su entrada y salida estándar
(transporte *stdio*, JSON-RPC 2.0).

Los cuatro programas ya guardan todo en archivos JSON dentro del directorio de presets
(`SINTE_PRESET_DIR` o `~/.config/sinte/presets`): presets de Sinte Osc en la raíz, kits de Sinte Drums
en `drums/`, presets de Sinte Sampler en `sampler/` y proyectos de Sinte Studio en `projects/`. El
estudio ya sabe renderizar pistas de los tres instrumentos a WAV (`sinte_preset::studio::render`).
Esta spec agrega un cuarto binario, `sinte-mcp`, que expone esas capacidades como herramientas.

## Clarifications

### Session 2026-12-15

- Q: ¿Qué cubre la primera etapa? → A: archivos. El servidor crea y guarda presets, kits, presets
  del sampler y proyectos del estudio, y los renderiza a WAV. Manejar un programa abierto en vivo
  (mover perillas mientras el usuario mira) queda para una segunda etapa con su propia spec.
- Q: ¿Los plugins CLAP/VST3? → A: fuera. Los maneja el DAW que los carga.
- Q: ¿Dónde escribe? → A: solo dentro de una carpeta de trabajo: la de `--dir`, o, sin `--dir`, el
  directorio de presets de Sinte (así lo que guarda aparece en las listas de los programas). Los
  nombres de archivo los arma el servidor a partir de nombres validados; las herramientas nunca
  reciben rutas de escritura.
- Q: ¿Puede sobrescribir? → A: solo si la llamada lo pide (`overwrite: true`). Sin eso, un archivo
  que ya existe es un error. El servidor nunca borra archivos.
- Q: ¿Y los WAV del usuario para el sampler? → A: se leen solo desde dentro de la carpeta de trabajo
  (ruta relativa, sin `..`; la ruta real, siguiendo enlaces, tiene que quedar dentro).
- Q: ¿Qué biblioteca MCP? → A: ninguna: el subconjunto de MCP que hace falta (herramientas por stdio)
  se implementa sobre `serde_json`, que ya está en el workspace. Ver research R1.
- Q: ¿Cómo se renderiza cada programa? → A: con el motor de Sinte Studio, que ya toca los tres
  instrumentos: Osc y Sampler como una pista con un clip de notas, Drums como una pista con SEQ que
  sigue al transporte. Ver research R2.

## Escenarios de usuario y pruebas *(obligatorio)*

### Historia 1 - Conectar Sinte a Claude (Prioridad: P1)

Como músico, quiero conectar Sinte en Claude Desktop o Claude Code con un bloque de configuración y
ver sus herramientas.

**Prueba independiente**: un cliente MCP arranca `sinte-mcp`, hace el saludo (`initialize`) y lista
las herramientas.

1. **Dado** `sinte-mcp --dir <carpeta>` configurado en el cliente, **cuando** el cliente arranca,
   **entonces** el saludo responde con el nombre, la versión y una versión del protocolo que el
   cliente entiende.
2. **Dado** el saludo hecho, **cuando** el cliente pide `tools/list`, **entonces** recibe las
   herramientas de los cuatro programas, cada una con descripción y esquema de argumentos.
3. **Dado** una carpeta que no existe, **entonces** `sinte-mcp` termina con un mensaje claro en la
   salida de error y código distinto de cero.

### Historia 2 - Diseñar un sonido de Sinte Osc y escucharlo (Prioridad: P1)

1. **Dado** «armame un bajo ácido», **cuando** el asistente llama a `osc_save_preset` con un nombre,
   un preset de partida y parámetros, **entonces** queda `<carpeta>/<nombre>.json` en formato
   `sinte-preset` y Sinte Osc lo abre.
2. **Dado** ese preset, **cuando** llama a `osc_render` con notas, **entonces** queda
   `<carpeta>/wav/<nombre>.wav` con esas notas.
3. **Dado** un parámetro fuera de rango, **entonces** se satura y la respuesta lo avisa; una clave
   desconocida es un error que nombra las claves válidas.

### Historia 3 - Escribir un patrón de Sinte Drums (Prioridad: P1)

1. **Dado** «un beat de house a 124», **cuando** el asistente llama a `drums_save_kit` con filas de
   16 pasos (`.` apagado, `x` golpe, `X` acento) por pista, **entonces** queda
   `<carpeta>/drums/<nombre>.json` y Sinte Drums lo abre con esos patrones.
2. **Dado** ese kit, **cuando** llama a `drums_render` con patrón, compases y tempo, **entonces** queda
   el WAV del patrón.

### Historia 4 - Preparar un sonido de Sinte Sampler (Prioridad: P2)

1. **Dado** un WAV dentro de la carpeta de trabajo (o un sample de fábrica), **cuando** el asistente
   llama a `sampler_save_preset` con la nota raíz y los parámetros, **entonces** queda
   `<carpeta>/sampler/<nombre>.json` y Sinte Sampler lo abre con ese sample.
2. **Dado** un WAV fuera de la carpeta (ruta absoluta, `..` o enlace que sale), **entonces** es un
   error y no se lee nada.
3. **Dado** ese preset, **cuando** llama a `sampler_render` con notas, **entonces** queda el WAV.

### Historia 5 - Armar una canción en Sinte Studio y exportarla (Prioridad: P1)

1. **Dado** «una canción con bajo, batería y pad», **cuando** el asistente llama a
   `studio_save_project` con pistas (cada una con un sonido guardado o de fábrica) y clips de notas,
   **entonces** queda `<carpeta>/projects/<nombre>.json` y Sinte Studio lo abre.
2. **Dado** ese proyecto, **cuando** llama a `studio_export`, **entonces** queda el WAV de la canción
   entera, como el botón EXPORT del estudio.

### Historia 6 - Saber qué hay (Prioridad: P2)

1. **Dado** la carpeta, **cuando** el asistente llama a `list_files`, **entonces** ve los presets,
   kits, presets del sampler, proyectos, samples y WAV que hay, y los nombres de fábrica.
2. **Dado** un programa, **cuando** llama a `list_parameters`, **entonces** ve cada parámetro con su
   clave, rango, valor por defecto, unidad y opciones.

## Requisitos *(obligatorio)*

- **FR-2001**: `sinte-mcp` DEBE hablar MCP por stdio: JSON-RPC 2.0, un mensaje por línea, con
  `initialize`, `notifications/initialized`, `ping`, `tools/list` y `tools/call`. La salida estándar
  lleva solo mensajes del protocolo; los logs van a la salida de error.
- **FR-2002**: DEBE aceptar las versiones del protocolo `2025-11-25`, `2025-06-18`, `2025-03-26` y
  `2024-11-05`: si el cliente pide una de ellas la usa; si no, propone la más nueva.
- **FR-2003**: DEBE ofrecer las herramientas de [contracts/mcp-tools.md](contracts/mcp-tools.md):
  `list_files`, `list_parameters`, `osc_save_preset`, `osc_render`, `drums_save_kit`,
  `drums_render`, `sampler_save_preset`, `sampler_render`, `studio_save_project` y `studio_export`.
- **FR-2004**: los archivos que escribe DEBEN usar los formatos existentes (`sinte-preset`,
  `sinte-drums-kit`, `sinte-sampler-preset`, `sinte-studio-project`) en las subcarpetas que usan los
  programas, para que estos los abran sin cambios.
- **FR-2005**: DEBE escribir solo dentro de la carpeta de trabajo, con nombres validados por
  `sinte_preset::validate_name`; NO DEBE borrar archivos; NO DEBE sobrescribir sin `overwrite: true`.
- **FR-2006**: DEBE leer samples del usuario solo dentro de la carpeta de trabajo (ver Clarifications).
- **FR-2007**: toda entrada se valida en la frontera (Principio III): claves desconocidas son error,
  valores no finitos son error, valores fuera de rango se saturan con aviso, notas fuera de 0–127 o
  velocidades fuera de 1–127 son error. Una línea de más de 1 MiB se rechaza sin leerla entera.
- **FR-2008**: los renders DEBEN ser deterministas (semilla fija) y acotados: 60 s para Osc, Drums y
  Sampler y 300 s para Studio, a 44 100, 48 000, 88 200 o 96 000 Hz (48 000 por defecto), WAV estéreo `f32`.
- **FR-2009**: un error de una herramienta DEBE volver como resultado con `isError: true` y un mensaje
  en español sin rutas fuera de la carpeta de trabajo; un error del protocolo, como error JSON-RPC.
- **FR-2010**: DEBE registrar con `tracing` los eventos de
  [contracts/logging-events.md](contracts/logging-events.md).
- **FR-2011**: `sinte-mcp` DEBE depender solo de `sinte-core` y `sinte-preset` (más `clap`, `anyhow`,
  `serde_json`, `hound`, `tracing`), nunca de `sinte-audio`, `sinte-gui`, `sinte-app` ni
  `sinte-plugin`: sin audio ni ventana, compila sin las bibliotecas de sistema de audio y gráficos.
- **FR-2012**: el README DEBE explicar cómo conectarlo en Claude Desktop y en Claude Code.

## Fuera de alcance

- Manejar un programa abierto en vivo (segunda etapa).
- Plugins CLAP/VST3, MIDI, reproducir audio desde el servidor.
- Transportes HTTP/SSE, recursos y *prompts* de MCP, paginación de `tools/list`.
- Automatización del estudio (spec 011) desde las herramientas: un proyecto que ya la tiene se exporta
  con ella, pero `studio_save_project` no la escribe.

## Criterios de éxito

- **SC-2001**: un cliente MCP oficial hace el saludo, lista las diez herramientas y las llama.
- **SC-2002**: los archivos que escribe el servidor se leen con los mismos lectores que usan los
  programas (`load_path_as`, `ProjectLibrary::load`) sin avisos.
- **SC-2003**: el mismo `osc_render` con los mismos argumentos da los mismos bytes.
- **SC-2004**: ningún intento de escribir o leer fuera de la carpeta de trabajo tiene éxito (tests).
- **SC-2005**: `make fmt lint test deny` y el CI del PR en verde.
