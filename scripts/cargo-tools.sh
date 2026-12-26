#!/bin/sh
# Instala herramientas de cargo en la versión fijada en `scripts/tools.properties`.
#
#   sh scripts/cargo-tools.sh "cargo-audit cargo-machete"
#
# Un solo argumento con los nombres separados por espacios, como los entrega
# `.github/actions/rust`. Una herramienta sin versión fijada detiene el guion.
set -eu
[ $# -eq 1 ] || {
  printf '%s\n' "Uso: sh scripts/cargo-tools.sh \"<herramienta> [<herramienta>...]\"" >&2
  exit 2
}
cd "$(dirname "$0")/.."
. scripts/cargo-jobs.sh
. scripts/file-limit.sh
for tool in $1; do
  version=$(sh scripts/version.sh "$tool")
  # --locked: cada herramienta se compila con las dependencias de su propio Cargo.lock.
  cargo install "$tool" --version "$version" --locked
done
