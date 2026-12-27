#!/bin/sh
# Lanza una orden con el tope de tamaño por archivo de `scripts/file-limit.sh`,
# desde la carpeta en la que se esté, y termina con el estado de esa orden:
#
#   sh scripts/limited.sh cargo run --locked -p sealedlines-protocol --example interop_generate -- artifacts/interop
#
# Es para lo que compila o prueba sin pasar por un guion que ya incluya el
# tope: `npm run package` y `npm run rebuild` (`package.json`) y los pasos
# sueltos de los flujos de GitHub.
set -eu
[ $# -gt 0 ] || {
  printf '%s\n' "Uso: sh scripts/limited.sh <orden> [<argumento>...]" >&2
  exit 2
}
# shellcheck source=scripts/file-limit.sh
. "$(dirname "$0")/file-limit.sh"
exec "$@"
