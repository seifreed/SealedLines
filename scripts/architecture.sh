#!/bin/sh
# Medida de arquitectura (decisión 0031). Vive en `scripts/architecture.mjs` y
# `scripts/architecture/`; este guion conserva la orden de siempre: sin
# argumentos informa y, con `--enforce`, termina con 1 si alguna medida
# incumple. Debe ejecutarse desde la raíz del repositorio.
set -eu
exec node scripts/architecture.mjs "$@"
