#!/bin/sh
# Acota los trabajos de compilación de Cargo. No se ejecuta: lo incluye, desde
# la raíz del repositorio, cada guion que llama a `cargo`:
#
#   . scripts/cargo-jobs.sh
#
# Respeta `CARGO_BUILD_JOBS` si viene dada. Si no, en un equipo de desarrollo la
# fija en el valor de `scripts/lib/cargo-jobs.mjs`, la única definición (la usan
# también los guiones de Node que lanzan `cargo`), y en CI la deja sin fijar:
# allí Cargo usa los núcleos del runner. Sin Node no fija nada y lo dice.
if [ -z "${CARGO_BUILD_JOBS:-}" ]; then
  if command -v node >/dev/null 2>&1; then
    cargo_jobs=$(node scripts/cargo-jobs.mjs)
    if [ -n "$cargo_jobs" ]; then
      CARGO_BUILD_JOBS=$cargo_jobs
      export CARGO_BUILD_JOBS
    fi
    unset cargo_jobs
  else
    printf '%s\n' "Sin Node no se acotan los trabajos de Cargo: fija CARGO_BUILD_JOBS." >&2
  fi
fi
