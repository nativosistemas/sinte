#!/usr/bin/env bash
# Versión web de Sinte Osc (spec 015): compila `sinte-osc-web` para wasm32 y genera con
# wasm-bindgen el sitio estático en OUT (por defecto target/web).
#
# Requisitos (una vez):
#   rustup target add wasm32-unknown-unknown
#   cargo install wasm-bindgen-cli --version <la de wasm-bindgen en Cargo.lock> --locked
# Para probarlo: `python3 -m http.server -d target/web 8080` y abrir http://localhost:8080
# (los módulos WebAssembly no se cargan desde file://).
set -euo pipefail

OUT="${1:-target/web}"
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
TARGET=wasm32-unknown-unknown
WASM="$ROOT/target/$TARGET/release/sinte-osc-web.wasm"

# wasm-bindgen exige que la CLI y el crate tengan exactamente la misma versión.
wanted="$(awk '/^name = "wasm-bindgen"$/ { getline; gsub(/"/, "", $3); print $3; exit }' "$ROOT/Cargo.lock")"
if ! command -v wasm-bindgen > /dev/null; then
    echo "error: falta wasm-bindgen; instala: cargo install wasm-bindgen-cli --version $wanted --locked" >&2
    exit 1
fi
have="$(wasm-bindgen --version | awk '{ print $2 }')"
if [ "$have" != "$wanted" ]; then
    echo "error: wasm-bindgen $have instalado, Cargo.lock pide $wanted" >&2
    echo "       cargo install wasm-bindgen-cli --version $wanted --locked --force" >&2
    exit 1
fi

cd "$ROOT"
cargo build --release --locked -p sinte-web --bin sinte-osc-web --target "$TARGET"
rm -rf "$OUT"
mkdir -p "$OUT"
wasm-bindgen --target web --no-typescript --out-dir "$OUT" "$WASM"
cp web/index.html "$OUT/index.html"
cp assets/icons/sinte-osc-256.png "$OUT/icon.png"
echo "Sinte Osc web en $OUT ($(du -sh "$OUT" | cut -f1)). Sírvelo con: python3 -m http.server -d $OUT 8080"
