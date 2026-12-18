# Gates locales equivalentes a CI. `make ci` debe pasar antes de abrir un PR.
CARGO ?= cargo

.PHONY: fmt fmt-check lint test cov deny audit bench ci run render smoke plugin plugin-install clean drums-run drums-render drums-smoke sampler-run sampler-render sampler-smoke studio-run studio-smoke voz-run voz-render voz-smoke voz-escucha voz-escucha-banco windows package web mcp

fmt:
	$(CARGO) fmt --all

fmt-check:
	$(CARGO) fmt --all -- --check

lint:
	$(CARGO) clippy --workspace --all-targets --locked -- -D warnings

test:
	$(CARGO) test --workspace --locked

cov:
	$(CARGO) llvm-cov --workspace --locked --lcov --output-path lcov.info
	$(CARGO) llvm-cov report -p sinte-core --fail-under-lines 85

deny:
	$(CARGO) deny check

audit:
	$(CARGO) audit

bench:
	$(CARGO) bench -p sinte-core

ci: fmt-check lint test deny audit

run:
	$(CARGO) run --release -p sinte-app

render:
	$(CARGO) run --release -p sinte-app -- render --note 69 --waveform saw --force a4-saw.wav

smoke:
	$(CARGO) run -p sinte-app -- play --no-midi --screenshot gui-smoke.ppm

# Caja de ritmos (spec 009).
drums-run:
	$(CARGO) run --release -p sinte-app --bin sinte-drums

drums-render:
	$(CARGO) run --release -p sinte-app --bin sinte-drums -- render --preset "808 Basic" --bars 4 --force drums-808.wav

drums-smoke:
	$(CARGO) run -p sinte-app --bin sinte-drums -- play --no-midi --screenshot drums-smoke.ppm

# Sampler (spec 014).
sampler-run:
	$(CARGO) run --release -p sinte-app --bin sinte-sampler

sampler-render:
	$(CARGO) run --release -p sinte-app --bin sinte-sampler -- render --preset "Pluck" --note 60 --force sampler-pluck.wav

sampler-smoke:
	$(CARGO) run -p sinte-app --bin sinte-sampler -- play --no-midi --screenshot sampler-smoke.ppm

# Voz cantada (spec 022).
voz-run:
	$(CARGO) run --release -p sinte-app --bin sinte-voz

voz-render:
	$(CARGO) run --release -p sinte-app --bin sinte-voz -- render --force specs/022-sinte-voz/escucha/cielito.json voz-cielito.wav

voz-smoke:
	$(CARGO) run -p sinte-app --bin sinte-voz -- play --no-midi --lyric "can-ta y no llo-res" --screenshot voz-smoke.ppm

# WAV de la prueba de escucha (SC-2204) en target/escucha.
voz-escucha:
	$(CARGO) build --release -p sinte-app --bin sinte-voz
	scripts/voz-escucha.sh target/release/sinte-voz target/escucha

# WAV de la prueba de escucha con un banco de voz (spec 023, SC-2301): make voz-escucha-banco BANCO=…
voz-escucha-banco:
	@test -n "$(BANCO)" || { echo "uso: make voz-escucha-banco BANCO=<carpeta del banco>"; exit 2; }
	$(CARGO) build --release -p sinte-app --bin sinte-voz
	scripts/voz-escucha-banco.sh "$(BANCO)" target/release/sinte-voz target/escucha-banco

# Estudio (spec 010).
studio-run:
	$(CARGO) run --release -p sinte-app --bin sinte-studio

studio-smoke:
	$(CARGO) run -p sinte-app --bin sinte-studio -- play --no-midi --screenshot studio-smoke.ppm

# Plugin CLAP + VST3 (spec 008): bundles en target/plugins.
plugin:
	$(CARGO) build --release --locked -p sinte-plugin
	scripts/bundle-plugin.sh target/release target/plugins

# Instala los bundles en las carpetas de usuario de Linux (~/.clap y ~/.vst3).
plugin-install: plugin
	mkdir -p $(HOME)/.clap $(HOME)/.vst3
	rm -rf $(HOME)/.clap/Sinte.clap $(HOME)/.vst3/Sinte.vst3
	cp -r target/plugins/Sinte.clap $(HOME)/.clap/
	cp -r target/plugins/Sinte.vst3 $(HOME)/.vst3/

# Descarga para usuarios del sistema actual: dist/Sinte-<versión>-Linux-x64.tar.gz
# (o macOS). Ver scripts/package.sh.
package:
	$(CARGO) build --release --locked -p sinte-app -p sinte-plugin
	scripts/package.sh $$(case "$$(uname -s)" in Darwin) echo macos;; *) echo linux;; esac) target/release dist

# Paquete para Windows x86_64 compilado desde Linux: dist/Sinte-<versión>-Windows-x64.zip
# (requisitos en el propio script).
windows:
	scripts/build-windows.sh

# Sinte en el navegador (specs 015 a 018): sitio estático en target/web, con una carpeta
# por programa (osc/, drums/, sampler/, studio/, voz/; spec 024).
# Requiere el target wasm32-unknown-unknown y wasm-bindgen-cli (ver scripts/build-web.sh).
web:
	scripts/build-web.sh target/web

clean:
	$(CARGO) clean

# Servidor MCP (spec 020): un asistente crea presets, kits y proyectos y los renderiza a WAV.
mcp:
	$(CARGO) build --release --locked -p sinte-mcp
