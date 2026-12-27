#!/bin/sh
# Etapa funcional de `scripts/check.sh`: una sola versión en todos los
# manifiestos, formato, análisis, tipos, pruebas, recetas, contratos congelados
# y medida de arquitectura. Se ejecuta desde la raíz del repositorio; cada paso
# que falla detiene la etapa.
set -eu
# Antes de llenar más el disco: la carpeta del proyecto y sus carpetas de
# compilación caben en su presupuesto, o la etapa no empieza.
sh scripts/disk-budget.sh
. scripts/cargo-jobs.sh
. scripts/file-limit.sh
npm run versions
npm run format
npm run lint
npm run build
npm test
npm --prefix verify run typecheck
npm run typecheck:scripts
# Verify: su núcleo y su línea de órdenes, y después la página. Se construye
# una vez y las pruebas abren ese archivo, no una construcción propia; exigen
# además que una construcción nueva dé los mismos bytes. La release hace lo
# mismo con el archivo que adjunta.
npm --prefix verify run test:core
verify_html=target/verify-html/sealedlines-verify.html
npm run build:verify-html -- --out "$verify_html"
SEALEDLINES_VERIFY_HTML=$verify_html npm run test:verify-html
npm run accessibility
npm run test:scripts
# Las fronteras de la interfaz: cada regla de `lint/borders.js` dispara y se aplica.
npm --prefix lint test
# Los catálogos de iOS llevan las claves, los plurales y los marcadores de Android.
node scripts/ios-strings.mjs
npm run architecture -- --enforce
npm run inventory
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
# Las capas internas, solas y sin soporte de pruebas: ahí se niega lo que su
# `clippy.toml` les prohíbe tocar (disco, entorno, procesos, red, reloj, azar).
cargo clippy -p sealedlines-protocol -p sealedlines-app -p sealedlines-desktop --lib --locked -- -D warnings
cargo test --workspace --locked
# Las reglas de producción del registro (nivel, formato, entorno y el aviso de
# pánico sin su mensaje) solo existen en el perfil de publicación.
cargo test --release --locked -p sealedlines-diagnostics
cargo build --workspace --locked
npm run interop
