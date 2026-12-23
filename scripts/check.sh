#!/bin/sh
set -eu
printf "%s\n" "Etapa funcional y de recetas"
sh scripts/functional.sh
printf "%s\n" "Etapa de dependencias"
sh scripts/dependencies.sh
