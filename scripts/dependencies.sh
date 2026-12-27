#!/bin/sh
# Etapa de dependencias de `scripts/check.sh`: avisos de seguridad, dependencias
# sin uso y versiones. Se ejecuta desde la raíz del repositorio.
#
# Los avisos de seguridad detienen siempre. Las versiones nuevas de npm también,
# salvo con SEALEDLINES_OUTDATED=report: los flujos de cada cambio y de la
# release lo fijan para que una publicación ajena posterior al commit no ponga
# en rojo un cambio que no la toca; el flujo programado de dependencias la
# exige sin esa variable (decisión 0031).
set -eu
case "${SEALEDLINES_OUTDATED:-strict}" in
  strict) outdated= ;;
  report) outdated=--report ;;
  *)
    printf '%s\n' "SEALEDLINES_OUTDATED solo admite «strict» o «report»." >&2
    exit 2
    ;;
esac
# `dependencies.yml` lanza esta etapa sola, sin `check.sh`: lleva su propio tope.
. scripts/file-limit.sh
cargo audit
cargo machete
npm audit
npm --prefix verify audit
npm --prefix lint audit
node scripts/outdated.mjs $outdated
