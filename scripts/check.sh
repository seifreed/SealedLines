#!/bin/sh
# El control completo del repositorio y su única definición: `npm run check`
# y los flujos de GitHub ejecutan este guion. Dos etapas, para que un fallo de
# consulta de dependencias no se confunda con el de una prueba funcional.
set -eu
cd "$(dirname "$0")/.."
# Las dos etapas son procesos hijos: heredan de aquí el tope de tamaño por archivo.
. scripts/file-limit.sh
printf "%s\n" "Etapa funcional y de recetas"
sh scripts/functional.sh
printf "%s\n" "Etapa de dependencias"
sh scripts/dependencies.sh
