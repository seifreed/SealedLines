#!/bin/sh
# Tope de tamaño por archivo para todo lo que lance un control. No se ejecuta:
# lo incluye, desde la raíz del repositorio, cada guion que compila o prueba:
#
#   . scripts/file-limit.sh
#
# Ningún archivo legítimo del proyecto se acerca al tope (el mayor producto de
# compilación no llega a 500 MiB). Una prueba o una herramienta que escriba sin
# fin recibe SIGXFSZ al alcanzarlo, en vez de llenar el disco.
#
# SEALEDLINES_FILE_LIMIT_KB cambia el tope (en KiB); `unlimited` lo quita. Solo
# se puede bajar: si el entorno ya trae un tope menor, se respeta. Donde el
# sistema no admite el tope (Windows), se dice y se sigue.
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
