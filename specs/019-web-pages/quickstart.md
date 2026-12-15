# Quickstart: Sinte en el navegador publicado en GitHub Pages (019)

## Activar Pages (una vez, dueño del repositorio)

1. En GitHub: **Settings → Pages**.
2. En **Build and deployment → Source**, elegir **GitHub Actions**.
3. En **Actions**, abrir el workflow **Pages** y pulsar **Run workflow** sobre `main` (o esperar al
   próximo push a `main`).

El run muestra la URL en el job `deploy` (entorno `github-pages`). Para este repositorio se espera
`https://nativosistemas.github.io/sinte/`.

## Comprobación manual

1. La portada muestra Sinte Osc, Drums, Sampler y Studio con sus iconos.
2. Cada programa abre su página; «Empezar» suena (ver la comprobación manual de las specs 015 a 018).
3. «Otros programas de Sinte» vuelve a la portada del sitio, no a `https://nativosistemas.github.io/`.
4. Con un teclado MIDI, el navegador pide permiso (Pages sirve por HTTPS).
5. En las herramientas del navegador, los `.wasm` llegan con `Content-Type: application/wasm`.

## Comprobación local de rutas

```bash
make web
scripts/check-web-paths.sh target/web
```
