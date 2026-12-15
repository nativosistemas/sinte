# Feature Specification: Sinte en el navegador publicado en GitHub Pages (019)

**Feature**: `019-web-pages` · **Creada**: 2026-12-15 · **Estado**: implementada (falta activar Pages en el repositorio)

**Entrada**: pedido del usuario: «¿Podés hacer una GitHub Pages WebAssembly de los cuatro?». Las specs
015 a 018 llevaron Sinte Osc, Drums, Sampler y Studio al navegador; el sitio solo existía como
artefacto del CI (`sinte-web`) o compilándolo con `make web`. Esta spec lo publica en GitHub Pages.

## Contexto

`scripts/build-web.sh` genera un sitio estático: una portada (`index.html`) y una carpeta por programa
(`osc/`, `drums/`, `sampler/`, `studio/`). GitHub Pages de un repositorio de proyecto sirve el sitio bajo
`https://<dueño>.github.io/<repo>/`, así que todas las rutas tienen que ser relativas. Pages sirve por
HTTPS, que es lo que piden Web Audio en algunos navegadores y Web MIDI.

## Clarifications

### Session 2026-12-15

- Q: ¿Desde qué rama se publica? → A: desde `main`, en cada push, con un workflow propio
  (`.github/workflows/pages.yml`) que usa `actions/upload-pages-artifact` y `actions/deploy-pages`.
  También se puede lanzar a mano (`workflow_dispatch`).
- Q: ¿Qué pasa en un PR? → A: el job `web` de `ci.yml` sigue armando el sitio como artefacto y ahora
  comprueba las rutas. El workflow de Pages solo corre en un PR que lo cambia (o cambia los scripts del
  sitio), y ahí arma el sitio sin desplegar.
- Q: ¿Quién activa Pages? → A: el dueño del repositorio, una vez: Settings → Pages → Source:
  «GitHub Actions». El workflow no lo activa solo (`configure-pages` con `enablement` queda fuera) porque
  es un cambio de configuración del repositorio.
- Q: ¿Portada nueva? → A: no; la de la spec 016 ya enlaza los cuatro programas con rutas relativas.

## Escenarios de usuario y pruebas *(obligatorio)*

### Historia 1 - Abrir Sinte sin compilar nada (Prioridad: P1)

Como músico, quiero abrir una dirección y tocar Sinte Osc, Drums, Sampler o Studio en el navegador.

**Prueba independiente**: con Pages activado, tras un push a `main`, abrir la URL del entorno
`github-pages` que muestra el run del workflow «Pages».

**Escenarios de aceptación**:

1. **Dado** que abro la URL del sitio, **entonces** veo la portada con los cuatro programas.
2. **Dado** la portada, **cuando** elijo un programa, **entonces** se abre su página, carga el módulo
   WebAssembly y «Empezar» suena como en `make web` local.
3. **Dado** un programa abierto, **cuando** pulso «Otros programas de Sinte», **entonces** vuelvo a la
   portada del sitio (no a la raíz del dominio).

### Historia 2 - El sitio publicado sigue a main (Prioridad: P1)

1. **Dado** un push a `main`, **entonces** el workflow «Pages» arma el sitio y lo despliega.
2. **Dado** un PR, **entonces** el job `web` falla si el sitio usa rutas absolutas o si un programa de la
   portada no tiene página, icono o módulo `.wasm`.

## Requisitos *(obligatorio)*

- **FR-1901**: un workflow DEBE armar el sitio con `scripts/build-web.sh` y desplegarlo en GitHub Pages
  en cada push a `main`, con un solo despliegue a la vez.
- **FR-1902**: las acciones DEBEN ir fijadas por SHA de commit con la versión en un comentario, como en
  `ci.yml`; el workflow tiene `contents: read` por defecto y `pages: write` e `id-token: write` solo en
  el job que despliega.
- **FR-1903**: `scripts/check-web-paths.sh` DEBE fallar si el HTML, el CSS o el JavaScript del sitio
  usan rutas absolutas, o si un programa enlazado en la portada no tiene `index.html`, `style.css`,
  `icon.png` y un `*_bg.wasm`. Corre en el job `web` de `ci.yml` y en el workflow de Pages.
- **FR-1904**: un PR NO DEBE desplegar.
- **FR-1905**: el README DEBE indicar la dirección del sitio y el paso de activación.

## Fuera de alcance

- Activar Pages en la configuración del repositorio (lo hace el dueño).
- Dominio propio, vistas previas por PR, `wasm-opt` y caché de los `.wasm`.

## Criterios de éxito

- **SC-1901**: con Pages activado, `https://nativosistemas.github.io/sinte/` muestra la portada y los
  cuatro programas cargan.
- **SC-1902**: el job `web` y el workflow «Pages» pasan en el PR de esta spec.
