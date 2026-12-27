#!/bin/sh
# Tope de tamaño por archivo para lo que lanza quien lo incluye. No se ejecuta:
# lo incluye un guion, y vale para él y para todos los procesos que lance
# después:
#
#   . scripts/file-limit.sh               desde la raíz del repositorio
#   . "$(dirname "$0")/file-limit.sh"     desde cualquier carpeta
#
# Qué guiones lo incluyen, cuáles no y por qué consta en `BUILD.md` («Disco y
# memoria de las compilaciones»), y `scripts/file-limit-coverage.test.mjs` falla
# si un guion, un paso de un flujo o una receta nueva se queda sin decidir.
# Una orden suelta se lanza con él así: `sh scripts/limited.sh <orden>`.
#
# Ningún archivo legítimo del proyecto se acerca al tope (el mayor producto de
# compilación no llega a 500 MiB). Una prueba o una herramienta que escriba sin
# fin recibe SIGXFSZ al alcanzarlo, en vez de llenar el disco.
#
# SEALEDLINES_FILE_LIMIT_KB cambia el tope (en KiB); con `unlimited` este guion
# no pone ninguno y queda el que traiga el entorno. Solo se puede bajar: si el
# entorno ya trae un tope menor, se respeta. Donde el sistema no admite el tope
# (Windows), se dice y se sigue.
#
# `ulimit -f` cuenta en bloques de 1024 bytes en unos shells (el `sh` de macOS)
# y de 512 en otros (dash). Se le da el número de KiB tal cual: el tope real es
# el indicado o, donde el bloque es de 512, su mitad. Nunca más.
file_limit_kb=${SEALEDLINES_FILE_LIMIT_KB:-4194304}
if [ "$file_limit_kb" != unlimited ]; then
  case $file_limit_kb in
    '' | *[!0-9]*)
      printf '%s\n' "SEALEDLINES_FILE_LIMIT_KB no es un número de KiB: $file_limit_kb" >&2
      exit 2
      ;;
  esac
  file_limit_blocks=$file_limit_kb
  file_limit_now=$(ulimit -f 2>/dev/null || printf unlimited)
  if [ "$file_limit_now" = unlimited ] || [ "$file_limit_now" -gt "$file_limit_blocks" ]; then
    ulimit -f "$file_limit_blocks" 2>/dev/null ||
      printf '%s\n' "Este sistema no admite un tope de tamaño por archivo: se sigue sin él." >&2
  fi
  unset file_limit_blocks file_limit_now
fi
unset file_limit_kb
