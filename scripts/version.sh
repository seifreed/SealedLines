#!/bin/sh
# Imprime la versión fijada de una herramienta, leída de su única fuente:
#
#   rust                    rust-toolchain.toml
#   node                    .node-version
#   android-<clave>         mobile/android/gradle.properties (sealedlines.<clave>)
#   cualquier otra          scripts/tools.properties
#
#   sh scripts/version.sh npm
#   sh scripts/version.sh android-ndk
#
# Termina con error si la herramienta no consta: una receta nunca instala «la
# versión vacía».
set -eu

[ $# -eq 1 ] || {
  printf '%s\n' "Uso: sh scripts/version.sh <herramienta>" >&2
  exit 2
}
root=$(cd "$(dirname "$0")/.." && pwd)

# property <archivo> <clave>: valor de `clave=valor`, sin el retorno de carro.
property() {
  key=$(printf '%s' "$2" | sed 's/[.[\*^$/]/\\&/g')
  sed -n "s/^$key=//p" "$1" | tr -d '\r'
}

case "$1" in
  rust) value=$(sed -n 's/^channel = "\(.*\)"$/\1/p' "$root/rust-toolchain.toml" | tr -d '\r') ;;
  node) value=$(tr -d '[:space:]' <"$root/.node-version") ;;
  android-*) value=$(property "$root/mobile/android/gradle.properties" "sealedlines.${1#android-}") ;;
  *) value=$(property "$root/scripts/tools.properties" "$1") ;;
esac

# Exactamente una línea con valor: ni ausente ni repetida.
[ -n "$value" ] && [ "$(printf '%s\n' "$value" | wc -l | tr -d ' ')" -eq 1 ] || {
  printf '%s\n' "No hay una versión fijada para «$1»." >&2
  exit 1
}
printf '%s\n' "$value"
