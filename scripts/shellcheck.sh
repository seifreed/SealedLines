#!/bin/sh
# Analiza los guiones de shell del repositorio con ShellCheck en la versión
# fijada en `scripts/tools.properties`. Con otra versión no analiza nada: sus
# avisos no serían los que pasa el flujo de GitHub (`check.yml`, trabajo
# `recipes`).
#
# Queda fuera de `scripts/check.sh` porque ese guion se ejecuta en seis
# destinos y ShellCheck no publica binario para todos; el análisis no depende
# de la plataforma y basta hacerlo una vez.
set -eu
cd "$(dirname "$0")/.."
version=$(sh scripts/version.sh shellcheck)
installed=$(shellcheck --version 2>/dev/null | sed -n 's/^version: //p' || true)
[ "$installed" = "$version" ] || {
  printf '%s\n' "Hace falta ShellCheck $version (instalado: ${installed:-ninguno})." >&2
  exit 1
}
shellcheck scripts/*.sh
printf '%s\n' "ShellCheck $version: guiones de shell sin avisos"
