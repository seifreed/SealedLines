#!/bin/sh
# Ejecuta una prueba de Rust marcada con `#[ignore]` y exige que se haya
# ejecutado exactamente una:
#
#   sh scripts/ignored-test.sh sealedlines-protocol interop_cross_platform
#
# `cargo test <filtro>` termina con 0 aunque el filtro no case con ninguna
# prueba: si la prueba cambia de nombre, el control pasaría sin comprobar nada.
# Aquí eso es un fallo, y también que el filtro case con más de una.
#
# Termina con el estado de cargo si falla, y con 1 si no se ejecutó una sola
# prueba. Lo usan `scripts/interop.mjs` y el trabajo `cross-platform` de
# `check.yml`; la prueba lee su carpeta de SEALEDLINES_INTEROP_DIR.
set -eu
[ $# -eq 2 ] || {
  printf '%s\n' "Uso: sh scripts/ignored-test.sh <paquete> <prueba>" >&2
  exit 2
}
cd "$(dirname "$0")/.."
. scripts/cargo-jobs.sh
. scripts/file-limit.sh
results=$(mktemp)
trap 'rm -f "$results"' EXIT
trap 'exit 1' HUP INT TERM
# La compilación se ve según avanza (stderr); los resultados, al terminar.
status=0
cargo test --locked -p "$1" "$2" -- --ignored --nocapture >"$results" || status=$?
cat "$results"
[ "$status" -eq 0 ] || exit "$status"
# Una línea «test result: ok. N passed; …» por binario de pruebas.
passed=$(awk '/^test result: ok\. [0-9]+ passed;/ { total += $4 } END { print total + 0 }' "$results")
[ "$passed" -eq 1 ] || {
  printf '%s\n' "Se esperaba ejecutar una prueba llamada «$2» en $1 y se ejecutaron $passed." >&2
  exit 1
}
