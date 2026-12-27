#!/bin/sh
# El control completo del repositorio y su única definición: `npm run check`
# y los flujos de GitHub ejecutan este guion. Dos etapas, para que un fallo de
# consulta de dependencias no se confunda con el de una prueba funcional.
set -eu
cd "$(dirname "$0")/.."
# El tope de tamaño por archivo, para todo lo que lance este guion. Cada etapa
# lo incluye además por su cuenta, porque también se lanzan solas.
. scripts/file-limit.sh
printf "%s\n" "Etapa funcional y de recetas"
sh scripts/functional.sh
printf "%s\n" "Etapa de dependencias"
sh scripts/dependencies.sh
