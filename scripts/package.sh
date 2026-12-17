#!/usr/bin/env bash
# Empaqueta los programas ya compilados en una descarga para usuarios finales.
#
#   scripts/package.sh <linux|windows|macos> [DIR_DE_BUILD] [DIR_DE_SALIDA]
#
# DIR_DE_BUILD: carpeta con los binarios y la biblioteca del plugin (por defecto target/release).
# DIR_DE_SALIDA: donde se crean la carpeta y el archivo (por defecto dist).
#
# Nombre: Sinte-<versión>-<sistema>-<arquitectura>, con la versión de [workspace.package]:
#   linux    Sinte-X.Y.Z-Linux-x64.tar.gz           bin/, plugins/, share/ (menú e iconos),
#                                                   install.sh, uninstall.sh
#   windows  Sinte-X.Y.Z-Windows-x64.zip            Sinte Osc/, Sinte Drums/, Sinte Studio/, Plugins/
#   macos    Sinte-X.Y.Z-macOS-AppleSilicon.zip     igual que Windows
# Todos llevan LEEME.txt, LICENSE-MIT, LICENSE-APACHE y SHA256SUMS (de los archivos de dentro).
#
# Imprime la ruta del archivo creado.
set -euo pipefail

os="${1:-}"
build_dir="${2:-target/release}"
out_dir="${3:-dist}"
root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root"

version="$(sed -n '/^\[workspace.package\]/,/^\[/s/^version = "\(.*\)"/\1/p' Cargo.toml)"
if [ -z "$version" ]; then
  echo "no se encontró la versión en [workspace.package] de Cargo.toml" >&2
  exit 1
fi

case "$os" in
  linux) name="Sinte-$version-Linux-x64" ext="" ;;
  windows) name="Sinte-$version-Windows-x64" ext=".exe" ;;
  macos) name="Sinte-$version-macOS-AppleSilicon" ext="" ;;
  *)
    echo "uso: $0 <linux|windows|macos> [DIR_DE_BUILD] [DIR_DE_SALIDA]" >&2
    exit 2
    ;;
esac

# Binario → carpeta (Windows / macOS) con el nombre que ve el usuario.
programs=("sinte-osc:Sinte Osc" "sinte-drums:Sinte Drums" "sinte-studio:Sinte Studio" "sinte-voz:Sinte Voz")

mkdir -p "$out_dir"
stage="$out_dir/$name"
rm -rf "${stage:?}" "$out_dir/$name.zip" "$out_dir/$name.tar.gz"
mkdir -p "$stage"

for entry in "${programs[@]}"; do
  bin="${entry%%:*}"
  folder="${entry#*:}"
  src="$build_dir/$bin$ext"
  if [ ! -f "$src" ]; then
    echo "no existe $src: compila antes con 'cargo build --release -p sinte-app'" >&2
    exit 1
  fi
  if [ "$os" = linux ]; then
    install -D -m 755 "$src" "$stage/bin/$bin"
  else
    mkdir -p "$stage/$folder"
    cp "$src" "$stage/$folder/$bin$ext"
    chmod 755 "$stage/$folder/$bin$ext"
  fi
done

plugins_dir="$stage/Plugins"
if [ "$os" = linux ]; then
  plugins_dir="$stage/plugins"
fi
if [ "$os" = windows ]; then
  BUNDLE_OS=windows scripts/bundle-plugin.sh "$build_dir" "$plugins_dir" > /dev/null
else
  scripts/bundle-plugin.sh "$build_dir" "$plugins_dir" > /dev/null
fi

if [ "$os" = linux ]; then
  for entry in "${programs[@]}"; do
    bin="${entry%%:*}"
    install -D -m 644 "packaging/linux/$bin.desktop" "$stage/share/applications/$bin.desktop"
    for size in 16 32 48 256; do
      install -D -m 644 "assets/icons/$bin-$size.png" \
        "$stage/share/icons/hicolor/${size}x$size/apps/$bin.png"
    done
  done
  install -m 755 packaging/linux/install.sh packaging/linux/uninstall.sh "$stage/"
fi

leeme="$(sed "s/@VERSION@/$version/g" "packaging/LEEME-$os.txt")"
if [ "$os" = windows ]; then
  # Saltos de línea CRLF para que el Bloc de notas antiguo lo muestre bien.
  printf '%s\n' "$leeme" | sed 's/$/\r/' > "$stage/LEEME.txt"
else
  printf '%s\n' "$leeme" > "$stage/LEEME.txt"
fi
cp LICENSE-MIT LICENSE-APACHE "$stage/"

checksum=(sha256sum)
if ! command -v sha256sum > /dev/null; then
  checksum=(shasum -a 256) # macOS
fi
(cd "$stage" && find . -type f ! -name SHA256SUMS -print0 | sort -z | xargs -0 "${checksum[@]}" > SHA256SUMS)

# Archivo final, con rutas relativas (válidas también en Git Bash de Windows).
cd "$out_dir"
if [ "$os" = linux ]; then
  tar -czf "$name.tar.gz" "$name"
  archive="$name.tar.gz"
else
  if command -v zip > /dev/null; then
    zip -qry "$name.zip" "$name"
  else
    python="$(command -v python3 || command -v python)"
    "$python" -c 'import shutil, sys; shutil.make_archive(sys.argv[1], "zip", ".", sys.argv[1])' "$name"
  fi
  archive="$name.zip"
fi
echo "$out_dir/$archive"
