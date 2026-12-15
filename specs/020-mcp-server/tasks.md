---
description: "Lista de tareas de la spec 020: servidor MCP para Sinte Osc, Drums, Sampler y Studio"
---

# Tasks: Servidor MCP de Sinte (020)

**Input**: [spec.md](spec.md), [plan.md](plan.md), [research.md](research.md),
[data-model.md](data-model.md), [contracts/](contracts/), [quickstart.md](quickstart.md)

**Tests**: cada módulo trae sus tests unitarios; `tests/protocol.rs` recorre las diez herramientas y
abre lo que escriben con los lectores de `sinte-preset` (los mismos que usan los programas);
`tests/cli.rs` prueba el binario por stdio.

## Fase 1: base

- [x] T001 Crate `sinte-mcp` en el workspace (solo `sinte-core` y `sinte-preset`; sin dependencias nuevas,
  research R1). Enmienda de la constitución 1.4.0 (cuarta raíz de composición) y regla en `CLAUDE.md`.
- [x] T002 Test primero: `args.rs` (lectura estricta de argumentos: claves desconocidas, tipos, rangos).
- [x] T003 Test primero: `workspace.rs` (nombres válidos, subcarpetas dentro de la carpeta aunque haya
  enlaces, `create_new` sin `overwrite`, reemplazo atómico con él, limpieza de archivos a medias, rutas de
  samples relativas sin `..`).
- [x] T004 Test primero: `notes.rs` (negras → ticks, duración mínima de 1 tick, límites) y `params.rs`
  (números, etiquetas de opciones, saturación con aviso, tabla de `list_parameters`).
- [x] T005 Test primero: `render.rs` (opciones, frecuencias de `SampleRate::for_render`, cola, límite de
  duración) sobre el motor del estudio (research R2).

## Fase 2: herramientas (US1–US5)

- [x] T006 `list_files` y `list_parameters` (US1).
- [x] T007 `osc_save_preset` y `osc_render` (US2): el preset abre con `PresetLibrary`; el render suena, dura
  lo esperado y es determinista.
- [x] T008 `drums_save_kit` y `drums_render` (US3): filas `.xX`, patrones reemplazados enteros, el kit abre
  con `drum_library`; el render suena y dura N compases.
- [x] T009 `sampler_save_preset` y `sampler_render` (US4): sample de fábrica o `.wav` de la carpeta,
  validado antes de guardar; rutas fuera de la carpeta rechazadas; sin sample no se renderiza.
- [x] T010 `studio_save_project` y `studio_export` (US5): el proyecto se valida con `Project::from_json`
  antes de escribir y abre con `project_library`; la exportación dura la canción más la cola.

## Fase 3: protocolo y binario (US6)

- [x] T011 Test primero: `protocol.rs` (lectura acotada a 1 MiB, `initialize` con negociación de versión,
  `ping`, `tools/list`, `tools/call`, errores JSON-RPC, lotes rechazados, notificaciones sin respuesta,
  errores de herramienta con `isError`).
- [x] T012 `main.rs` (`--dir`, `--log-format`, códigos de salida 0/1/2, logs a la salida de error) y
  `tests/cli.rs`.
- [x] T013 Comprobación de interoperabilidad con el SDK oficial de MCP para Python (cliente stdio:
  `initialize`, `tools/list`, `tools/call`, `ping`). Hecha a mano, no queda en el CI.

## Fase 4: cierre

- [x] T014 README (sección «Sinte con Claude (MCP)», arquitectura, spec 020), `make mcp`, quickstart y
  build release de `sinte-mcp` en el job `test` de `ci.yml`.
- [x] T015 `make fmt lint test` en verde para `sinte-mcp`; `cargo deny check` y `cargo audit`.
- [ ] T016 Pruebas manuales del quickstart con Claude Desktop y Claude Code, y abrir en los cuatro
  programas lo que guardó el servidor. Las hace el dueño del repositorio.
