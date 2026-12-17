#!/bin/sh
# Desinstala lo que instaló install.sh. No toca tus presets, kits ni proyectos
# (~/.config/sinte); bórralos a mano si ya no los quieres.
set -eu

bin_dir="${SINTE_BIN_DIR:-$HOME/.local/bin}"
data_dir="${XDG_DATA_HOME:-$HOME/.local/share}"
apps_dir="$data_dir/applications"
icons_dir="$data_dir/icons/hicolor"

for program in sinte-osc sinte-drums sinte-studio sinte-voz; do
  rm -f "$bin_dir/$program" "$apps_dir/$program.desktop"
  for size in 16x16 32x32 48x48 256x256; do
    rm -f "$icons_dir/$size/apps/$program.png"
  done
done
rm -rf "$HOME/.clap/Sinte.clap" "$HOME/.vst3/Sinte.vst3"

command -v update-desktop-database > /dev/null 2>&1 && update-desktop-database "$apps_dir" > /dev/null 2>&1 || true
command -v gtk-update-icon-cache > /dev/null 2>&1 && gtk-update-icon-cache -q -t "$icons_dir" > /dev/null 2>&1 || true
echo "Sinte desinstalado (tus presets y proyectos en ~/.config/sinte siguen ahí)."
