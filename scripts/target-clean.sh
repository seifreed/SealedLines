#!/bin/sh
# Limpia de `target` lo que se acumula del propio proyecto y conserva las
# dependencias de terceros ya compiladas, que son lo caro de rehacer.
#
#   sh scripts/target-clean.sh            limpia
#   sh scripts/target-clean.sh --dry-run  dice qué borraría, sin borrar
#
# Cargo crea unidades nuevas de cada paquete del espacio de trabajo con cada
# combinación de perfil, características y paquetes pedidos, y nunca borra las
# anteriores: `cargo clean --workspace` borra solo esas unidades, en todos los
# perfiles. `target/llvm-cov-target` lo crea `cargo llvm-cov` en medidas
# manuales de cobertura; ningún guion lo lee y se rehace al volver a medir.
#
# Actúa sobre el `target` del árbol desde el que se lanza (o `CARGO_TARGET_DIR`).
# No lo lances mientras otra compilación use esa misma carpeta.
set -eu
dry=
case "$#:${1:-}" in
  0:) set -- --workspace ;;
  1:--dry-run)
    dry=1
    set -- --workspace --dry-run
    ;;
  *)
    printf '%s\n' "Uso: sh scripts/target-clean.sh [--dry-run]" >&2
    exit 2
    ;;
esac
cd "$(dirname "$0")/.."
target=${CARGO_TARGET_DIR:-target}
cargo clean "$@"
coverage=$target/llvm-cov-target
if [ -d "$coverage" ]; then
  if [ -n "$dry" ]; then
    printf '%s\n' "Se borraría $coverage ($(du -sk "$coverage" | cut -f1) KiB)."
  else
    rm -rf "$coverage"
    printf '%s\n' "Borrado $coverage."
  fi
fi
