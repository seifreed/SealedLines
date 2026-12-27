#!/bin/sh
# Analiza los guiones de shell del repositorio y los pasos `run` de las
# acciones compuestas con ShellCheck en la versión
# fijada en `scripts/tools.properties`. Con otra versión no analiza nada: sus
# avisos no serían los que pasa el flujo de GitHub (`check.yml`, trabajo
# `recipes`).
#
# Queda fuera de `scripts/check.sh` porque ese guion se ejecuta en seis
# destinos y ShellCheck no publica binario para todos; el análisis no depende
# de la plataforma y basta hacerlo una vez.
set -eu
cd "$(dirname "$0")/.."
. scripts/file-limit.sh
version=$(sh scripts/version.sh shellcheck)
installed=$(shellcheck --version 2>/dev/null | sed -n 's/^version: //p' || true)
[ "$installed" = "$version" ] || {
  printf '%s\n' "Hace falta ShellCheck $version (instalado: ${installed:-ninguno})." >&2
  exit 1
}
shellcheck scripts/*.sh

# Las acciones compuestas (`.github/actions/*/action.yml`): actionlint solo lee
# los flujos, así que sus pasos `run` no pasaban por ningún análisis. Aquí cada
# `run` debe ser una sola orden en su línea (lo largo va a un guion de
# `scripts/`, que ya se analiza arriba), sin expresiones `${{ }}` (los valores
# entran por `env`), y todas esas órdenes se analizan como un guion de bash.
actions=$(mktemp)
trap 'rm -f "$actions"' EXIT
# Una señal detiene el guion: sin `exit`, la trampa la absorbe y se sigue.
trap 'exit 1' HUP INT TERM
printf '%s\n' '#!/bin/bash' >"$actions"
for action in .github/actions/*/action.yml; do
  awk -v file="$action" '
    /^[[:space:]]*(-[[:space:]]+)?run:/ {
      order = $0
      sub(/^[[:space:]]*(-[[:space:]]+)?run:[[:space:]]*/, "", order)
      if (order == "" || order ~ /^[|>]/) {
        printf "%s:%d: el paso run ocupa varias líneas; llévalo a un guion de scripts/.\n", file, NR > "/dev/stderr"
        bad = 1
      } else if (index(order, "${{")) {
        printf "%s:%d: el paso run lleva una expresión ${{ }}; pásala por env.\n", file, NR > "/dev/stderr"
        bad = 1
      } else {
        printf "# %s:%d\n%s\n", file, NR, order
      }
    }
    END { exit bad }
  ' "$action" >>"$actions"
done
runs=$(grep -c '^# \.github/actions/' "$actions" || true)
# Sin ninguna orden leída, el análisis no habría mirado nada: es un fallo, no un acierto.
[ "$runs" -gt 0 ] || {
  printf '%s\n' "No se leyó ningún paso run de las acciones compuestas." >&2
  exit 1
}
shellcheck "$actions"
printf '%s\n' "ShellCheck $version: guiones de shell y $runs pasos run de las acciones compuestas sin avisos"
