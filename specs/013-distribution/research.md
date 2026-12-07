# Research: descargas para usuarios finales (013)

**Feature**: `013-distribution` · **Fecha**: 2026-12-07 · **Estado**: implementada

Objetivo: que quien descarga Sinte distinga a simple vista los tres programas (Sinte Osc, Sinte
Drums, Sinte Studio) y los plugins, en Windows, Linux y macOS.

## Decisiones

### D1. Binario `sinte` → `sinte-osc`

- **Decisión**: el binario del sintetizador pasa a llamarse `sinte-osc`, como su ventana («Sinte Osc»)
  y en línea con `sinte-drums` y `sinte-studio`.
- **Impacto**: el comando de la CLI cambia (`sinte-osc render …`). `cargo run -p sinte-app` sigue
  abriendo el sintetizador (`default-run`). Presets, directorios de datos y el cliente MIDI no cambian.

### D2. Un paquete por sistema: `Sinte-<versión>-<sistema>-<arquitectura>`

- **Decisión**: `Sinte-X.Y.Z-Windows-x64.zip`, `Sinte-X.Y.Z-Linux-x64.tar.gz` y
  `Sinte-X.Y.Z-macOS-AppleSilicon.zip`, generados por `scripts/package.sh` en local y en CI.
- **Rationale**: Sinte Studio usa los dos instrumentos, así que van juntos; los nombres con sistema
  legible sustituyen a los target triples (`x86_64-pc-windows-msvc`), que no dicen nada al usuario.
- **Alternativa descartada**: un archivo por programa (más descargas en la release sin ventaja real).

### D3. Icono y VERSIONINFO en cada `.exe` — nueva dependencia `embed-resource`

- **Decisión**: `crates/sinte-app/build.rs` genera un `.rc` por binario (icono de `assets/*.ico` +
  nombre del producto, descripción y versión) y lo enlaza solo en ese binario con
  `embed_resource::compile_for`. Fuera de Windows no hace nada.
- **Por qué una dependencia**: `embed-resource` (MIT, solo build-dependency, no llega al binario)
  localiza `rc.exe` del Windows SDK con MSVC y usa `x86_64-w64-mingw32-windres` de llvm-mingw en la
  compilación cruzada `gnullvm`. Hacerlo a mano exigiría buscar el SDK en el registro de Windows.
- **Alternativas descartadas**: `winres`/`winresource` (no permiten un recurso distinto por binario
  del mismo paquete); dividir `sinte-app` en tres paquetes (más cambios sin beneficio).

### D4. Icono de ventana y `app_id`

- **Decisión**: cada ventana usa el PNG de 256 px de su programa (`assets/icons/`) y un `app_id`
  igual al nombre del binario, que coincide con `StartupWMClass` del lanzador `.desktop` de Linux.
  El PNG se decodifica con `eframe::icon_data` (ya disponible); si falla, queda el icono por defecto.

### D5. Linux: `install.sh` por usuario, sin sudo

- **Decisión**: binarios en `~/.local/bin`, lanzadores en `~/.local/share/applications`, iconos en
  `~/.local/share/icons/hicolor/<tamaño>/apps`, plugins en `~/.clap` y `~/.vst3`; `uninstall.sh` lo
  deshace sin tocar presets ni proyectos. La release de Linux se compila en Ubuntu 22.04 (glibc 2.35)
  para que funcione en más distribuciones.
- **Pendiente** (fuera de alcance): AppImage o Flatpak, firma de código en Windows y notarización en
  macOS.
