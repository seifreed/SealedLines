#!/bin/sh
# Mide los criterios C1–C10 de la decisión 0018. La medida vive en
# `scripts/architecture.mjs` y `scripts/architecture/`; este guion conserva la
# orden de siempre: sin argumentos informa y, con `--enforce`, termina con 1 si
# alguna medida incumple. Debe ejecutarse desde la raíz del repositorio.
set -eu
exec node scripts/architecture.mjs "$@"
