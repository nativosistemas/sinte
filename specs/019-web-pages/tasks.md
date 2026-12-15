---
description: "Lista de tareas de la spec 019: Sinte en el navegador publicado en GitHub Pages"
---

# Tasks: Sinte en el navegador publicado en GitHub Pages (019)

**Input**: [spec.md](spec.md), [plan.md](plan.md), [quickstart.md](quickstart.md)

**Tests**: la comprobación de rutas (`scripts/check-web-paths.sh`) se prueba primero con un sitio
falso (rutas relativas: pasa; `href="/osc/"` o un programa sin `.wasm`: falla) y después con el sitio
real en el CI.

- [x] T001 Test primero: `scripts/check-web-paths.sh` (rutas absolutas en HTML, CSS y JS; programas de
  la portada completos), probado con un sitio falso que pasa y otro que falla.
- [x] T002 Paso `scripts/check-web-paths.sh target/web` en el job `web` de `ci.yml`.
- [x] T003 `.github/workflows/pages.yml`: build (sitio, comprobación, artefacto de Pages) y deploy (no en
  PR), acciones fijadas por SHA, permisos por job, concurrencia.
- [x] T004 README: dirección del sitio y activación de Pages; spec 019 en la tabla de specs.
- [ ] T005 Activar Pages (Settings → Pages → Source: «GitHub Actions»). Lo hace el dueño del
  repositorio.
- [ ] T006 Prueba manual en el sitio publicado (quickstart).
