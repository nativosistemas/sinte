#!/usr/bin/env bash
# Empaqueta la biblioteca `sinte-plugin` ya compilada como bundles CLAP y VST3 (spec 008).
#
#   scripts/bundle-plugin.sh [DIR_DE_BUILD] [DIR_DE_SALIDA]
#
# DIR_DE_BUILD: carpeta con la biblioteca (por defecto target/release).
# DIR_DE_SALIDA: donde se crean Sinte.clap y Sinte.vst3 (por defecto target/plugins).
# BUNDLE_OS (entorno, opcional): plataforma de la biblioteca cuando no es la de esta máquina
#   (compilación cruzada): `windows` empaqueta `sinte_plugin.dll` desde Linux o macOS.
# Estructura VST3: https://steinbergmedia.github.io/vst3_dev_portal (Plug-in Format Structure).
set -euo pipefail

build_dir="${1:-target/release}"
out_dir="${2:-target/plugins}"
name="Sinte"

platform="$(uname -s)"
if [ "${BUNDLE_OS:-}" = "windows" ]; then
  platform="MINGW-cross"
fi

case "$platform" in
  Linux)
    lib="$build_dir/libsinte_plugin.so"
    clap_bin="$out_dir/$name.clap"
    vst3_bin="$out_dir/$name.vst3/Contents/$(uname -m)-linux/$name.so"
    ;;
  Darwin)
    lib="$build_dir/libsinte_plugin.dylib"
    clap_bin="$out_dir/$name.clap/Contents/MacOS/$name"
    vst3_bin="$out_dir/$name.vst3/Contents/MacOS/$name"
    ;;
  MINGW* | MSYS* | CYGWIN*)
    lib="$build_dir/sinte_plugin.dll"
    clap_bin="$out_dir/$name.clap"
    vst3_bin="$out_dir/$name.vst3/Contents/x86_64-win/$name.vst3"
    ;;
  *)
    echo "plataforma no soportada: $platform" >&2
    exit 1
    ;;
esac

if [ ! -f "$lib" ]; then
  echo "no existe $lib: compila antes con 'cargo build --release -p sinte-plugin'" >&2
  exit 1
fi

rm -rf "$out_dir/$name.clap" "$out_dir/$name.vst3"
mkdir -p "$(dirname "$clap_bin")" "$(dirname "$vst3_bin")"
cp "$lib" "$clap_bin"
cp "$lib" "$vst3_bin"

if [ "$platform" = "Darwin" ]; then
  # En macOS ambos formatos son bundles con Info.plist.
  for kind in clap vst3; do
    cat > "$out_dir/$name.$kind/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleExecutable</key><string>$name</string>
  <key>CFBundleIdentifier</key><string>rs.sinte.sinte.$kind</string>
  <key>CFBundleName</key><string>$name</string>
  <key>CFBundlePackageType</key><string>BNDL</string>
  <key>CFBundleInfoDictionaryVersion</key><string>6.0</string>
</dict>
</plist>
PLIST
    printf 'BNDL????' > "$out_dir/$name.$kind/Contents/PkgInfo"
  done
fi

echo "$out_dir/$name.clap"
echo "$out_dir/$name.vst3"
