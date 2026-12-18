#!/usr/bin/env bash
# Versión web de Sinte (specs 015 a 018 y 024): compila los binarios web de `sinte-web` para wasm32
# y genera con wasm-bindgen el sitio estático en OUT (por defecto target/web):
#
#   OUT/index.html          portada con la lista de programas
#   OUT/<programa>/         un programa: index.html, <binario>.js, <binario>_bg.wasm, icon.png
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
# Programas del sitio: carpeta, binario de `sinte-web` e icono en assets/icons.
PROGRAMS=(
    "osc sinte-osc-web sinte-osc-256.png"
    "drums sinte-drums-web sinte-drums-256.png"
    # Sinte Sampler aún no tiene icono propio: usa el de Sinte, como en escritorio.
    "sampler sinte-sampler-web sinte-osc-256.png"
    "studio sinte-studio-web sinte-studio-256.png"
    "voz sinte-voz-web sinte-voz-256.png"
)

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
cargo build --release --locked -p sinte-web --bins --target "$TARGET"
rm -rf "$OUT"
mkdir -p "$OUT"
cp web/index.html web/style.css "$OUT/"
for program in "${PROGRAMS[@]}"; do
    read -r dir bin icon <<< "$program"
    mkdir -p "$OUT/$dir"
    wasm-bindgen --target web --no-typescript --out-dir "$OUT/$dir" \
        "$ROOT/target/$TARGET/release/$bin.wasm"
    cp "web/$dir.html" "$OUT/$dir/index.html"
    cp web/style.css "$OUT/$dir/style.css"
    cp "assets/icons/$icon" "$OUT/$dir/icon.png"
done
echo "Sinte web en $OUT ($(du -sh "$OUT" | cut -f1)). Sírvelo con: python3 -m http.server -d $OUT 8080"
