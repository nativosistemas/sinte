#!/usr/bin/env bash
# Compila Sinte para Windows (x86_64) desde Linux y deja el paquete en dist/windows.
#
#   scripts/build-windows.sh
#
# Requisitos (una sola vez):
#   1. Biblioteca estándar de Rust para el target:
#        rustup target add x86_64-pc-windows-gnullvm
#      (ejecutado dentro del repositorio, para que se instale en la toolchain fijada por
#      rust-toolchain.toml y no en la toolchain por defecto).
#   2. llvm-mingw (clang + lld + libc++ para Windows) en el PATH, o descomprimido en
#      target/toolchains/ (https://github.com/mstorsjo/llvm-mingw/releases, variante
#      «ucrt-ubuntu-…-x86_64»; comprueba el SHA-256 publicado antes de descomprimir).
#
# Salida: dist/Sinte-<versión>-Windows-x64/ (una carpeta por programa, Plugins, LEEME.txt,
# licencias y SHA256SUMS) y dist/Sinte-<versión>-Windows-x64.zip (ver scripts/package.sh).
#
# Los binarios oficiales de release se compilan en CI con MSVC (`release.yml`); este script
# es el equivalente local, sin necesidad de una máquina Windows.
set -euo pipefail

target="x86_64-pc-windows-gnullvm"
triple="x86_64-w64-mingw32"
root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root"

# llvm-mingw local (target/toolchains/llvm-mingw-*/bin) si no está ya en el PATH.
if ! command -v "$triple-clang" > /dev/null; then
  for dir in "$root"/target/toolchains/llvm-mingw-*/bin; do
    if [ -x "$dir/$triple-clang" ]; then
      PATH="$dir:$PATH"
    fi
  done
fi
if ! command -v "$triple-clang" > /dev/null; then
  echo "falta llvm-mingw ($triple-clang): ver los requisitos al principio de este script" >&2
  exit 1
fi
if ! rustc --print target-libdir --target "$target" > /dev/null 2>&1 \
  || [ ! -d "$(rustc --print target-libdir --target "$target")" ]; then
  # El target va por toolchain: tiene que estar en la fijada por rust-toolchain.toml.
  toolchain="$(rustup show active-toolchain 2> /dev/null | cut -d' ' -f1)"
  echo "falta el target de Rust en la toolchain del proyecto:" >&2
  echo "  rustup target add $target --toolchain ${toolchain:-<toolchain>}" >&2
  exit 1
fi

# Enlazador y compilador de C/C++ (este último para `clap-wrapper`, el puente VST3).
export CARGO_TARGET_X86_64_PC_WINDOWS_GNULLVM_LINKER="$triple-clang"
export CC_x86_64_pc_windows_gnullvm="$triple-clang"
export CXX_x86_64_pc_windows_gnullvm="$triple-clang++"
export AR_x86_64_pc_windows_gnullvm="llvm-ar"
# Todo estático (CRT, libunwind y libc++): los .exe y el plugin no necesitan DLL de llvm-mingw.
# rustc enlaza `libc++.a` él mismo, así que necesita saber en qué carpeta de llvm-mingw está.
cxx_lib_dir="$(dirname "$("$triple-clang++" -print-file-name=libc++.a)")"
# `-luuid`: los GUID `FOLDERID_*` que usa `clap-wrapper` viven en `libuuid.a` de mingw (con
# MSVC van en las cabeceras).
# `clap-wrapper` pide `Shell32` con mayúscula; en un sistema de archivos que distingue
# mayúsculas la biblioteca de importación es `libshell32.a`. Alias en una carpeta auxiliar.
shim_dir="$root/target/toolchains/windows-lib-shims"
mkdir -p "$shim_dir"
ln -sf "$("$triple-clang" -print-file-name=libshell32.a)" "$shim_dir/libShell32.a"
export CARGO_TARGET_X86_64_PC_WINDOWS_GNULLVM_RUSTFLAGS="-C target-feature=+crt-static -L native=$cxx_lib_dir -L native=$shim_dir -C link-arg=-luuid"
export CXXSTDLIB_x86_64_pc_windows_gnullvm="static=c++"
# `clap-wrapper` y el SDK de VST3 usan `std::vector` y `std::terminate` sin incluir <vector>
# ni <exception>: con MSVC llegan por otras cabeceras, con libc++ no. Se incluyen a la fuerza
# en lugar de parchear la dependencia.
export CXXFLAGS_x86_64_pc_windows_gnullvm="-include vector -include exception ${CXXFLAGS_x86_64_pc_windows_gnullvm:-}"

cargo build --release --locked -p sinte-app --target "$target"
cargo build --release --locked -p sinte-plugin --target "$target"

build_dir="target/$target/release"

# Comprobaciones de los binarios: sin DLL de la cadena de compilación y con las mitigaciones
# del sistema activas (ASLR de alta entropía y DEP). La DLL del plugin es la que va dentro de
# Sinte.clap y Sinte.vst3.
status=0
for binary in "$build_dir"/sinte-osc.exe "$build_dir"/sinte-drums.exe "$build_dir"/sinte-studio.exe "$build_dir"/sinte-voz.exe \
  "$build_dir"/sinte_plugin.dll; do
  headers="$(llvm-readobj --file-headers --coff-imports "$binary")"
  if grep -Eiq 'Name: (libc\+\+|libunwind|libwinpthread)' <<< "$headers"; then
    echo "error: $binary depende de una DLL de llvm-mingw (enlace estático incompleto)" >&2
    status=1
  fi
  for flag in DYNAMIC_BASE NX_COMPAT HIGH_ENTROPY_VA; do
    if ! grep -q "IMAGE_DLL_CHARACTERISTICS_$flag" <<< "$headers"; then
      echo "error: $binary no tiene la mitigación $flag" >&2
      status=1
    fi
  done
done
if [ "$status" -ne 0 ]; then
  exit "$status"
fi

scripts/package.sh windows "$build_dir" dist
