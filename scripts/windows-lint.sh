#!/bin/sh
# Compila y analiza con Clippy el espacio de trabajo para Windows desde macOS
# o Linux: el código `cfg(windows)`, que en esos equipos no pasa por ningún
# otro control local. Usa el destino `x86_64-pc-windows-gnu` y el compilador
# de C de mingw-w64, con el que se construyen OpenSSL y SQLCipher; no enlaza
# ni ejecuta nada, así que no sustituye a los trabajos de Windows del flujo
# de GitHub, que compilan y prueban con MSVC.
#
# Queda fuera de `scripts/check.sh`, como `scripts/shellcheck.sh`: ese guion
# se ejecuta en seis destinos y aquí hace falta una herramienta, mingw-w64,
# que el proyecto no usa para nada más. Sin ella no analiza nada y lo dice.
set -eu
[ $# -eq 0 ] || {
  printf '%s\n' "Uso: sh scripts/windows-lint.sh" >&2
  exit 2
}
cd "$(dirname "$0")/.."
. scripts/cargo-jobs.sh
. scripts/file-limit.sh
target=x86_64-pc-windows-gnu
tools=x86_64-w64-mingw32
command -v "$tools-gcc" >/dev/null 2>&1 || {
  printf '%s\n' "Hace falta mingw-w64 ($tools-gcc) para compilar OpenSSL y SQLCipher." >&2
  exit 1
}
rustup target list --installed | grep -qx "$target" || {
  printf '%s\n' "Hace falta el destino de Rust $target: rustup target add $target" >&2
  exit 1
}
# El compilador se fija por destino: un `CC` del entorno, que vale para el
# equipo, no puede compilar para Windows.
CC_x86_64_pc_windows_gnu="$tools-gcc" \
  CXX_x86_64_pc_windows_gnu="$tools-g++" \
  AR_x86_64_pc_windows_gnu="$tools-ar" \
  RANLIB_x86_64_pc_windows_gnu="$tools-ranlib" \
  cargo clippy --target "$target" --workspace --all-targets --locked -- -D warnings
