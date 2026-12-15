# Research: Sinte Drums en el navegador (016)

Cada decisión: **Decisión** · **Por qué** · **Alternativas descartadas**.

## R0. Qué falta para Drums en `wasm32`

- **Hallazgo**: `DrumMachine`, `DrumShared`, `DrumsApp` y el formato de kits ya compilan para `wasm32`
  (la spec 015 dejó `sinte-gui` y `sinte-preset` compilando entero). `sinte-app` solo añade el hilo
  monitor (no existe en la web, R9 de la spec 015), `midir` (ya sustituido por Web MIDI) y la biblioteca
  en disco (ya sustituida por `TextStore`).
- **Conclusión**: no hace falta tocar el motor ni el formato; solo una raíz web para Drums y un método
  para actualizar el puerto MIDI de la cabecera.

## R1. Sin dependencias nuevas

- **Decisión**: ninguna dependencia nueva; se reutilizan las de la spec 015.
- **Por qué**: todo lo que necesita Drums en el navegador (Web Audio, Web MIDI, `localStorage`, `eframe`)
  ya está en `sinte-web`.

## R2. Un binario por programa con arranque común

- **Decisión**: el código común queda en `web/start.rs` (`boot`, `canvas`, `seed`, `audio_or_log`,
  `audio_label`, `run_panel`) y `web/app.rs` (`Panel`, `WebApp<P>`). Cada programa es un módulo con
  `main` y `launch`, y un binario que llama a su `main`.
- **Por qué**: cada página descarga solo el motor y el panel de su programa, y añadir un programa no toca
  el arranque de los demás.
- **Alternativas descartadas**:
  - Un binario para todos que elige el programa por la URL: cada página bajaría todos los motores.
  - Un crate por programa: repetiría arranque, MIDI, almacenamiento y consola.
  - Exportar funciones con `#[wasm_bindgen]` desde una sola librería: cambia el modelo de la spec 015
    (`fn main` sin exportaciones) sin ganar nada.

## R3. Kits en `localStorage`

- **Decisión**: `storage::library::<F: PresetFormat>(prefijo)` sirve a Sinte Osc y a Sinte Drums. Los
  kits usan `sinte-drums/kits/`; los presets de Osc siguen en `sinte-osc/presets/`.
- **Por qué**: `PresetLibraryOf::in_store` ya ignora las claves con otro prefijo, así que con prefijos
  que no se contienen entre sí cada programa solo ve lo suyo (test `each_program_keeps_its_own_keys`).
- **Alternativas descartadas**: `sinte-osc/presets/drums/` (como la subcarpeta `drums/` de escritorio):
  la lista de Osc vería claves `drums/<nombre>`; se ignorarían por nombre no válido, pero mezclar los
  espacios de nombres es frágil.

## R4. Sitio con portada y una carpeta por programa

- **Decisión**: `target/web/index.html` enlaza los programas; cada uno vive en `target/web/<carpeta>/`
  con `index.html` (copiado de `web/<carpeta>.html`), `style.css`, `icon.png` y lo que genera
  `wasm-bindgen`. `style.css` se copia en cada carpeta para que el artefacto de un programa funcione
  solo.
- **Por qué**: URLs estables por programa (`/osc/`, `/drums/`), cada página carga solo su `.wasm`, y un
  estilo común sin repetirlo en cada HTML.
- **Alternativas descartadas**: un HTML con marcadores que el script rellena (más difícil de leer y de
  abrir tal cual); dejar Sinte Osc en la raíz (la portada no tendría lugar).

## R5. CI

- **Decisión**: el job `web` existente sigue igual en sus pasos (clippy `wasm32` de `-p sinte-web`, que
  cubre la librería y los dos binarios, y `scripts/build-web.sh`) y publica tres artefactos: el sitio
  entero `sinte-web` y uno por programa.
- **Por qué**: el CI de WebAssembly ya existía; solo hace falta que cubra el programa nuevo.
