#!/usr/bin/env bash
# Renderiza los WAV de la prueba de escucha de Sinte Voz (spec 022, SC-2204).
#
# Uso: scripts/voz-escucha.sh [BINARIO_SINTE_VOZ] [DIR_DE_SALIDA]
#
# Deja un WAV por partitura de specs/022-sinte-voz/escucha (vocales, palabras de cada ronda y
# cielito) en DIR_DE_SALIDA (por defecto target/escucha).
# Escúchalos sin mirar los .json y anota lo que oyes en specs/022-sinte-voz/escucha/resultados.md.
set -euo pipefail

bin="${1:-target/release/sinte-voz}"
out="${2:-target/escucha}"
src="specs/022-sinte-voz/escucha"

if [ ! -x "$bin" ]; then
  echo "no existe $bin: compila antes con 'cargo build --release -p sinte-app --bin sinte-voz'" >&2
  exit 1
fi
mkdir -p "$out"
for score in "$src"/*.json; do
  name="$(basename "$score" .json)"
  "$bin" --log-level warn render --force "$score" "$out/$name.wav"
done
