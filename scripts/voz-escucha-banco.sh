#!/usr/bin/env bash
# Renderiza los WAV de la prueba de escucha de Sinte Voz con un banco de voz (spec 023, SC-2301).
#
# Uso: scripts/voz-escucha-banco.sh CARPETA_DEL_BANCO [BINARIO_SINTE_VOZ] [DIR_DE_SALIDA]
#
# Deja un WAV por partitura de specs/023-voz-concatenativa/escucha en DIR_DE_SALIDA (por defecto
# target/escucha-banco), cantado con el banco. El banco no se copia ni se guarda en el repo.
# Escúchalos sin mirar los .json y anota lo que oyes en
# specs/023-voz-concatenativa/escucha/resultados.md.
set -euo pipefail

bank="${1:?falta la carpeta del banco: scripts/voz-escucha-banco.sh CARPETA}"
bin="${2:-target/release/sinte-voz}"
out="${3:-target/escucha-banco}"
src="specs/023-voz-concatenativa/escucha"

if [ ! -x "$bin" ]; then
  echo "no existe $bin: compila antes con 'cargo build --release -p sinte-app --bin sinte-voz'" >&2
  exit 1
fi
mkdir -p "$out"
"$bin" --log-level warn banco info "$bank" | head -n 5
for score in "$src"/*.json; do
  name="$(basename "$score" .json)"
  "$bin" --log-level warn render --force --bank "$bank" "$score" "$out/$name.wav"
done
