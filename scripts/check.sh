#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
# El tope de tamaño por archivo, para todo lo que lance este guion. Cada etapa
# lo incluye además por su cuenta, porque también se lanzan solas.
. scripts/file-limit.sh
# Separar etapas distingue fallos de consulta de dependencias de fallos funcionales.
printf "%s\n" "Etapa funcional y de recetas"
sh scripts/functional.sh
printf "%s\n" "Etapa de dependencias"
sh scripts/dependencies.sh
