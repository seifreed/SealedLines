#!/bin/sh
# Presupuesto de disco del proyecto: mide la carpeta entera y sus carpetas de
# compilación con un solo recorrido (`du -k`) y falla si alguna pasa de su tope.
#
#   sh scripts/disk-budget.sh
#
# Topes (en GiB, lo que enseña `du -sh`):
#   - la carpeta del proyecto entera, con `target`, `node_modules` y los
#     worktrees de `.claude/worktrees`: 80;
#   - cada carpeta de compilación: 50. Lo son `target`, `target/ios/DerivedData`,
#     los tres `node_modules`, `mobile/android/app/build`, `mobile/android/build`
#     y `mobile/android/.gradle`, en la raíz y en cada worktree.
# Aviso, sin fallo: un `target` por encima de 15 GiB. Una compilación limpia del
# espacio de trabajo ocupa unos 3 GiB y todos los destinos juntos (publicación,
# iOS, Android, Windows) no llegan a 8; el doble de eso ya es acumulación de
# generaciones que Cargo no borra, y queda lejos del tope para limpiar con calma.
#
# Lanzado desde un worktree mide el proyecto que lo contiene: el tope de 80 GiB
# es de la carpeta entera, no de cada copia.
#
# Variables, todas en KiB salvo la primera (las usan las pruebas):
#   SEALEDLINES_DISK_ROOT            carpeta que se mide
#   SEALEDLINES_DISK_PROJECT_KB      tope de la carpeta entera
#   SEALEDLINES_DISK_BUILD_KB        tope de cada carpeta de compilación
#   SEALEDLINES_DISK_TARGET_WARN_KB  aviso de cada `target`
#
# Salida: 0 dentro del presupuesto (con avisos o sin ellos), 1 si algo lo pasa,
# 2 si un tope no es un número o la carpeta no se pudo medir.
set -eu
[ $# -eq 0 ] || {
  printf '%s\n' "Uso: sh scripts/disk-budget.sh" >&2
  exit 2
}
gib=1048576
project_kb=${SEALEDLINES_DISK_PROJECT_KB:-$((80 * gib))}
build_kb=${SEALEDLINES_DISK_BUILD_KB:-$((50 * gib))}
warn_kb=${SEALEDLINES_DISK_TARGET_WARN_KB:-$((15 * gib))}
for limit in "$project_kb" "$build_kb" "$warn_kb"; do
  case "$limit" in
    '' | *[!0-9]*)
      printf '%s\n' "Los topes de disco son números enteros de KiB; se recibió «${limit}»." >&2
      exit 2
      ;;
  esac
done
if [ -n "${SEALEDLINES_DISK_ROOT:-}" ]; then
  cd "$SEALEDLINES_DISK_ROOT"
else
  cd "$(dirname "$0")/.."
  root=$(pwd -P)
  case "$root" in
    */.claude/worktrees/*) cd "${root%/.claude/worktrees/*}" ;;
  esac
fi
# Las rutas de los mensajes parten de la carpeta medida; awk la lee del entorno
# para no interpretar sus barras invertidas en Windows.
SEALEDLINES_DISK_MEASURED=$(pwd)
export SEALEDLINES_DISK_MEASURED
# `du` termina con error si otra compilación borra un archivo mientras recorre;
# lo que cuenta es que llegue al total, y eso lo comprueba awk.
{ du -k . 2>/dev/null || true; } | awk \
  -v project_kb="$project_kb" -v build_kb="$build_kb" -v warn_kb="$warn_kb" '
  function gib(kb) { return sprintf("%.1f GiB", kb / 1048576) }
  # Orden que limpia una carpeta de compilación; `tree` es la raíz o un worktree.
  function remedy(tree, kind, path,    how) {
    if (kind == "target") how = "sh " tree "scripts/target-clean.sh (lo acumulado del proyecto) o rm -rf " path " (todo)"
    else if (kind ~ /node_modules$/) how = "rm -rf " path " (vuelve con npm ci)"
    else how = "rm -rf " path
    if (tree != "") how = how "; si el worktree ya está integrado, git worktree remove " substr(tree, 1, length(tree) - 1)
    return how
  }
  BEGIN {
    FS = "\t"
    total = -1
    worktree = "^[.]claude/worktrees/[^/]+/"
    kinds["target"]
    kinds["target/ios/DerivedData"]
    kinds["node_modules"]
    kinds["verify/node_modules"]
    kinds["lint/node_modules"]
    kinds["mobile/android/app/build"]
    kinds["mobile/android/build"]
    kinds["mobile/android/.gradle"]
  }
  {
    path = substr($0, index($0, "\t") + 1)
    if (path == ".") { total = $1; next }
    path = substr(path, 3)
    tree = ""
    kind = path
    if (path ~ worktree) {
      sub(worktree, "", kind)
      tree = substr(path, 1, length(path) - length(kind))
    }
    if (!(kind in kinds)) next
    count++
    size[count] = $1
    name[count] = path
    order[count] = remedy(tree, kind, path)
    if (kind == "target") isTarget[count] = 1
    if ($1 > largest) { largest = $1; largestName = path }
  }
  END {
    if (total < 0) {
      print "No se pudo medir la carpeta del proyecto con du." > "/dev/stderr"
      exit 2
    }
    for (i = 1; i <= count; i++) {
      if (size[i] > build_kb) {
        printf "Disco: %s ocupa %s y el tope de una carpeta de compilación es %s. Límpiala con: %s\n", name[i], gib(size[i]), gib(build_kb), order[i] > "/dev/stderr"
        failed = 1
      } else if (isTarget[i] && size[i] > warn_kb) {
        printf "Aviso de disco: %s ocupa %s, más de %s: es acumulación de compilaciones anteriores. Límpiala con: %s\n", name[i], gib(size[i]), gib(warn_kb), order[i] > "/dev/stderr"
        warned = 1
      }
    }
    if (total > project_kb) {
      printf "Disco: la carpeta del proyecto ocupa %s y su tope es %s. Sus carpetas de compilación:\n", gib(total), gib(project_kb) > "/dev/stderr"
      for (i = 1; i <= count; i++)
        printf "  %s  %s  ->  %s\n", gib(size[i]), name[i], order[i] > "/dev/stderr"
      failed = 1
    }
    if (failed || warned) printf "Las rutas y las órdenes parten de %s\n", ENVIRON["SEALEDLINES_DISK_MEASURED"] > "/dev/stderr"
    if (failed) exit 1
    printf "Disco: el proyecto ocupa %s de %s", gib(total), gib(project_kb)
    if (count > 0) printf "; la mayor carpeta de compilación, %s, %s de %s", largestName, gib(largest), gib(build_kb)
    print "."
  }'
