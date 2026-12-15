#!/usr/bin/env bash
# Comprueba que el sitio web de Sinte (scripts/build-web.sh) solo use rutas relativas (spec 019).
# En GitHub Pages el sitio vive en https://<dueño>.github.io/<repo>/, no en la raíz del dominio:
# un enlace como href="/osc/" o un import desde "/…" apuntaría fuera del sitio.
#
#   scripts/check-web-paths.sh [OUT]   (por defecto target/web)
set -euo pipefail

OUT="${1:-target/web}"
if [ ! -f "$OUT/index.html" ]; then
    echo "error: no hay sitio en $OUT; genéralo con: scripts/build-web.sh $OUT" >&2
    exit 1
fi

status=0
# HTML: atributos href/src/action con ruta absoluta ("/…" o "//host…").
if grep -rnE --include='*.html' '(href|src|action)="/' "$OUT"; then
    echo "error: el HTML de arriba usa rutas absolutas; usa rutas relativas (./, ../)" >&2
    status=1
fi
# CSS: url(/…).
if grep -rnE --include='*.css' "url\\(['\"]?/" "$OUT"; then
    echo "error: el CSS de arriba usa rutas absolutas en url()" >&2
    status=1
fi
# JavaScript: módulos importados desde la raíz.
if grep -rnE --include='*.js' --include='*.html' "(from|import\\()[[:space:]]*['\"]/" "$OUT"; then
    echo "error: el JavaScript de arriba importa módulos desde una ruta absoluta" >&2
    status=1
fi
# Cada programa de la portada tiene su carpeta con página, módulo e icono.
while read -r dir; do
    for file in index.html icon.png style.css; do
        if [ ! -f "$OUT/$dir/$file" ]; then
            echo "error: la portada enlaza $dir/, pero falta $OUT/$dir/$file" >&2
            status=1
        fi
    done
    if ! compgen -G "$OUT/$dir/*_bg.wasm" > /dev/null; then
        echo "error: la portada enlaza $dir/, pero no hay módulo .wasm en $OUT/$dir" >&2
        status=1
    fi
done < <(grep -oE 'href="[a-z]+/"' "$OUT/index.html" | sed -E 's/href="([a-z]+)\/"/\1/')

if [ "$status" -eq 0 ]; then
    echo "Sitio en $OUT: solo rutas relativas y $(grep -cE 'href="[a-z]+/"' "$OUT/index.html") programas completos."
fi
exit "$status"
