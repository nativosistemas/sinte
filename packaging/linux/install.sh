#!/bin/sh
# Instala Sinte para el usuario actual (sin sudo):
#   - programas en ~/.local/bin (sinte-osc, sinte-drums, sinte-studio, sinte-voz)
#   - lanzadores e iconos en el menú de aplicaciones
#   - plugins Sinte.clap y Sinte.vst3 en ~/.clap y ~/.vst3
#
#   ./install.sh               instala todo
#   ./install.sh --no-plugins  instala solo los programas
#
# Para desinstalar: ./uninstall.sh
set -eu

here="$(cd "$(dirname "$0")" && pwd)"
bin_dir="${SINTE_BIN_DIR:-$HOME/.local/bin}"
data_dir="${XDG_DATA_HOME:-$HOME/.local/share}"
apps_dir="$data_dir/applications"
icons_dir="$data_dir/icons/hicolor"
programs="sinte-osc sinte-drums sinte-studio sinte-voz"

plugins=1
for arg in "$@"; do
  case "$arg" in
    --no-plugins) plugins=0 ;;
    -h | --help)
      sed -n '2,10p' "$0" | sed 's/^# \{0,1\}//'
      exit 0
      ;;
    *)
      echo "opción desconocida: $arg" >&2
      exit 2
      ;;
  esac
done

mkdir -p "$bin_dir" "$apps_dir"
for program in $programs; do
  install -m 755 "$here/bin/$program" "$bin_dir/$program"
  sed "s|@BINDIR@|$bin_dir|g" "$here/share/applications/$program.desktop" > "$apps_dir/$program.desktop"
  chmod 644 "$apps_dir/$program.desktop"
  for size_dir in "$here"/share/icons/hicolor/*; do
    size="$(basename "$size_dir")"
    mkdir -p "$icons_dir/$size/apps"
    install -m 644 "$size_dir/apps/$program.png" "$icons_dir/$size/apps/$program.png"
  done
  echo "instalado: $bin_dir/$program"
done

if [ "$plugins" -eq 1 ]; then
  mkdir -p "$HOME/.clap" "$HOME/.vst3"
  rm -rf "$HOME/.clap/Sinte.clap" "$HOME/.vst3/Sinte.vst3"
  cp -R "$here/plugins/Sinte.clap" "$HOME/.clap/"
  cp -R "$here/plugins/Sinte.vst3" "$HOME/.vst3/"
  echo "instalado: $HOME/.clap/Sinte.clap y $HOME/.vst3/Sinte.vst3"
fi

# Refresca el menú y la caché de iconos si las herramientas están disponibles.
command -v update-desktop-database > /dev/null 2>&1 && update-desktop-database "$apps_dir" > /dev/null 2>&1 || true
command -v gtk-update-icon-cache > /dev/null 2>&1 && gtk-update-icon-cache -q -t "$icons_dir" > /dev/null 2>&1 || true

case ":$PATH:" in
  *":$bin_dir:"*) ;;
  *) echo "aviso: $bin_dir no está en tu PATH; los lanzadores del menú funcionan igual." ;;
esac
echo "Listo: busca «Sinte Osc», «Sinte Drums» y «Sinte Studio» en el menú de aplicaciones."
