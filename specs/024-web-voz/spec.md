# Feature Specification: Sinte Voz en el navegador

**Feature Branch**: `024-web-voz`
**Created**: 2026-12-17
**Status**: Draft
**Input**: «¿podés poner acá el link?» (sumar Sinte Voz, spec 022, a la portada web de Sinte, spec 019).

## User Scenarios & Testing

### User Story 1 - Cantar en el navegador (Priority: P1)

Quien abre la portada de Sinte en GitHub Pages ve «Sinte Voz» con su icono, entra, pulsa
**Empezar**, escribe una letra y la canta con el teclado del ordenador o un teclado MIDI, sin
instalar nada.

**Independent Test**: `make web`, servir `target/web` y abrir `voz/`: el panel es el de escritorio,
la letra inicial está escrita y cada nota canta la sílaba siguiente.

**Acceptance Scenarios**:

1. **Given** la portada, **When** se mira la lista de programas, **Then** aparece «Sinte Voz» con el
   icono del micrófono (`assets/icons/sinte-voz-256.png`) y enlaza a `voz/`.
2. **Given** la página `voz/`, **When** se pulsa Empezar y se tocan notas, **Then** se canta «can-ta y
   no llo-res» sílaba por sílaba; al editar la letra, la siguiente nota canta la nueva.
3. **Given** un preset guardado con SAVE, **When** se recarga la página, **Then** sigue en la lista
   (`localStorage`, clave `sinte-voz/presets/<nombre>`), igual que en las pistas VOZ del estudio web.

### User Story 2 - Letra en vivo en el estudio web (Priority: P2)

En Sinte Studio en el navegador, la pista VOZ seleccionada canta en vivo la letra de su panel, como
en escritorio (en la spec 022 la versión web no conectaba esa cola).

### Edge Cases

- Sin audio (el navegador lo bloquea o no hay salida): el panel abre igual y lo indica en la cabecera.
- Sin Web MIDI: se toca con el teclado del ordenador.

## Requirements

- **FR-2401**: El sitio web tiene un programa más, `voz/`, con el binario `sinte-voz-web` de `sinte-web`,
  su página `web/voz.html`, el icono de Sinte Voz y una entrada en la portada.
- **FR-2402**: El panel, el motor, los presets de fábrica y las reglas de la letra son los de la spec 022,
  sin cambios. No hay render a WAV ni partituras en la versión web (el estudio web ya exporta).
- **FR-2403**: Los presets de usuario se guardan en `localStorage` con el prefijo `sinte-voz/presets/`,
  compartido con las pistas VOZ del estudio web.
- **FR-2404**: El estudio web entrega al panel las colas de letra en vivo de cada pista VOZ.
- **FR-2405**: CI publica `sinte-voz-web` como artefacto y GitHub Pages lo despliega con el resto.

## Success Criteria

- **SC-2401**: `make web` genera `target/web/voz/` y `scripts/check-web-paths.sh` pasa.
- **SC-2402**: El job `web` de CI (clippy para `wasm32` con `-D warnings`) queda en verde.
