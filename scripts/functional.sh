#!/bin/sh
# Etapa funcional de `scripts/check.sh`: formato, análisis, tipos, pruebas,
# recetas, contratos congelados y medida de arquitectura. Se ejecuta desde la
# raíz del repositorio; cada paso que falla detiene la etapa.
set -eu
npm run format
npm run lint
npm run build
npm test
npm --prefix verify run typecheck
npm run typecheck:scripts
npm run build:verify-html
npm --prefix verify test
npm run test:verify-html
npm run accessibility
npm run test:scripts
sh scripts/architecture.sh --enforce
npm run inventory
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo build --workspace --locked
npm run interop
