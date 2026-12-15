# Implementation Plan: Sinte en el navegador publicado en GitHub Pages (019)

**Branch**: `claude/project-thread-9k5zj1` | **Date**: 2026-12-15 | **Spec**: [spec.md](./spec.md)

## Summary

Sin cambios de código Rust. Un workflow nuevo, `.github/workflows/pages.yml`, con dos jobs:

- **build**: los mismos pasos que el job `web` de `ci.yml` (toolchain 1.99.1 con `wasm32`, caché,
  `wasm-bindgen` con la versión de `Cargo.lock`), `scripts/build-web.sh target/web`,
  `scripts/check-web-paths.sh target/web` y `actions/upload-pages-artifact`.
- **deploy** (no en PR): entorno `github-pages`, `actions/deploy-pages`, permisos `pages: write` e
  `id-token: write` solo aquí.

Disparadores: push a `main`, `workflow_dispatch` y PR que cambie el workflow o los scripts del sitio
(solo build). Concurrencia `pages-deploy` sin cancelar el despliegue en curso.

`scripts/check-web-paths.sh` comprueba las rutas relativas y que cada programa de la portada esté
completo; también corre en el job `web` de `ci.yml`.

## Technical Context

**Dependencias**: ninguna de Rust. Acciones nuevas: `actions/upload-pages-artifact` v5.0.0
(`fc324d3`) y `actions/deploy-pages` v5.0.1 (`368f825`), fijadas por SHA; Dependabot ya cubre
`github-actions`.

**Rutas**: la portada enlaza `osc/`, `drums/`, `sampler/`, `studio/`; cada página carga `./<bin>.js`,
`icon.png` y `style.css`, y vuelve con `../`; `wasm-bindgen --target web` resuelve el `.wasm` con
`import.meta.url`. Todo funciona bajo `/sinte/`.

**Almacenamiento**: `localStorage` es por origen (`https://nativosistemas.github.io`), compartido con
otros sitios Pages del mismo dueño; las claves ya llevan el prefijo `sinte-*`.

## Constitution Check

- Principio II (seguridad): permisos mínimos por job, acciones fijadas por SHA, sin secretos.
- Flujo de trabajo: los gates de CI no cambian; se suma la comprobación de rutas al job `web`.
- Sin cambios en los principios: no hace falta enmendar la constitución.
