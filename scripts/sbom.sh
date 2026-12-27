#!/bin/sh
# Valida y puntúa el inventario con sbom-tools (https://github.com/sbom-tool/sbom-tools).
# Sin argumentos usa el inventario local; admite varios archivos.
set -eu
# shellcheck source=scripts/file-limit.sh
. "$(dirname "$0")/file-limit.sh"
version=$(sh "$(dirname "$0")/version.sh" sbom-tools)
if ! command -v sbom-tools >/dev/null; then
  echo "Falta sbom-tools. Instálalo con: cargo install sbom-tools --version $version --locked" >&2
  exit 1
fi
if ! sbom-tools --version | head -n 1 | grep -q " $version\$"; then
  echo "Se requiere sbom-tools $version: la puntuación depende de la versión." >&2
  exit 1
fi
[ $# -gt 0 ] || set -- artifacts/SBOM.cdx.json
for sbom in "$@"; do
  echo "== $sbom"
  # Elementos mínimos NTIA y nota A (90 o más) en el perfil estándar, sin incumplimientos.
  sbom-tools validate "$sbom" --standard ntia -o summary
  sbom-tools quality "$sbom" --profile standard --min-score 90 --fail-on-noncompliant
done
