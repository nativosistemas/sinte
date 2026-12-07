# Feature Specification: Plugin CLAP / VST3

**Feature**: `008-plugin-clap-vst3` · **Estado**: implementado · **Fecha**: 2026-11-14

## Contexto

Sinte es una aplicación suelta: suena, pero no se puede componer con él. Un DAW ya ofrece pistas,
secuenciación, automatización y mezcla; lo que falta es poder cargar Sinte dentro como instrumento.

## Historias de usuario

- **US1 (P1)**: Como músico quiero cargar Sinte en una pista de instrumento de mi DAW y tocarlo con sus clips MIDI.
  *Aceptación*: el DAW lista «Sinte» como instrumento; una nota del clip suena en su posición exacta.
- **US2 (P1)**: Quiero automatizar cualquier control desde el DAW y ver su valor con su unidad.
- **US3 (P1)**: Al guardar y reabrir el proyecto, cada instancia de Sinte recupera su sonido.
- **US4 (P1)**: Quiero abrir el mismo panel de Sinte dentro del DAW; lo que muevo en él se oye, el DAW lo ve
  y lo puede grabar como automatización.
- **US5 (P2)**: Mis presets de usuario son los mismos en la aplicación y en el plugin.
- **US6 (P2)**: Quiero varias instancias independientes en el mismo proyecto.

## Requisitos funcionales

- **FR-801**: Nuevo crate `sinte-plugin` (biblioteca dinámica) que expone un instrumento **CLAP** con id estable
  `rs.sinte.sinte`, nombre «Sinte», una entrada de notas y una salida de audio estéreo `f32`. El mismo binario
  exporta **VST3** envolviendo el plugin CLAP.
- **FR-802**: Eventos exactos a la muestra: notas (dialecto CLAP y MIDI crudo), Note Off, choke y cambios de
  parámetro se aplican en su frame dentro del bloque. Notas fuera de 0–127 y MIDI mal formado se ignoran.
- **FR-803**: Los 35 parámetros se exponen automatizables, con id = `ParamId::index()` (estable; los nuevos se
  añaden al final), nombre completo en inglés y módulo (Oscillator, Filter, Amp, LFO, Delay, Reverb, Output).
  Los continuos se exponen normalizados `0..1` con la curva de su perilla; los discretos, con su valor entero.
  Texto ↔ valor con unidad en ambos sentidos («1.2 kHz», «-6 dB», «L30», «Saw»).
- **FR-804**: Entrada del anfitrión saneada en la frontera: valores no finitos se ignoran, fuera de rango se
  saturan, ids desconocidos se ignoran, frecuencia de muestreo fuera de 8–384 kHz ⇒ la activación falla.
- **FR-805**: Estado = el JSON de preset (spec 005), con su mismo límite de tamaño y validación. Un estado
  inválido se rechaza sin cambiar nada.
- **FR-806**: Editor: el panel de `sinte-gui` incrustado en la ventana del DAW (X11, Win32, Cocoa), redimensionable
  conservando la proporción (60 %–400 %), con escala de pantalla. Teclado en pantalla y presets funcionan igual.
  Al cerrar el editor se sueltan las notas que el panel mantenía.
- **FR-807**: Lo que cambia en el panel se notifica al anfitrión: un arrastre es un gesto (inicio, valores, fin);
  un clic, la rueda o un preset, un gesto completo por parámetro. Lo que envía el anfitrión no se le devuelve.
- **FR-808**: El proceso de audio cumple el Principio I (sin reservas, locks, logs ni panics) y publica las
  mismas métricas que la aplicación (carga DSP, voces, nivel) para la cabecera y el medidor del panel.
- **FR-809**: Empaquetado: `make plugin` genera `Sinte.clap` y `Sinte.vst3`; `make plugin-install` los copia a las
  carpetas de usuario. CI y release construyen y publican los bundles por plataforma.

## Fuera de alcance

AU (macOS), LV2, sincronía con el tempo del DAW, velocidad de nota → sonido, MPE / expresión por nota,
modulación polifónica CLAP, pitch bend, lista de presets del anfitrión, salida en `f64`, firma de binarios.

## Criterios de éxito

- **SC-801**: Tests con un anfitrión CLAP real en proceso (`clack-host`): descubrimiento, puertos, 35 parámetros,
  nota exacta a la muestra, MIDI, automatización, entradas inválidas, ida y vuelta del estado, cambio de
  frecuencia de muestreo y negociación del editor.
- **SC-802**: Tests unitarios de la conversión de parámetros (ida y vuelta de todo texto mostrado), de la
  sincronización con el anfitrión y del estado.
- **SC-803**: El binario empaquetado exporta `clap_entry`, `GetPluginFactory`, `ModuleEntry` y `ModuleExit`, y su
  fábrica VST3 anuncia una clase «Sinte».
- **SC-804**: `make fmt lint test` en verde; la aplicación `sinte` no cambia de comportamiento.
