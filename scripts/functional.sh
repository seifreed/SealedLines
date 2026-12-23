#!/bin/sh
set -eu
npm run format
npm run lint
npm run build
npm test
npm --prefix verify run typecheck
npm run typecheck:scripts
node --test verify/verify.test.mjs
npm run build:verify-html
npm run test:verify-html
npm run accessibility
node scripts/package.test.mjs
node scripts/rebuild.test.mjs
node --test lint/outdated.test.mjs
node --test scripts/lib.test.mjs scripts/accessibility.test.mjs scripts/interop.test.mjs scripts/inventory.test.mjs scripts/inventory-components.test.mjs
npm run inventory
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
# Las pruebas se ejecutan una sola vez: su salida se enseña entera y la medida
# de arquitectura la lee en lugar de repetirlas.
test_log=$(mktemp)
trap 'rm -f "$test_log"' EXIT
tests_exit=0
cargo test --workspace --locked >"$test_log" 2>&1 || tests_exit=$?
cat "$test_log"
[ "$tests_exit" -eq 0 ] || exit "$tests_exit"
cargo build --workspace --locked
ARCHITECTURE_TEST_LOG="$test_log" sh scripts/architecture.sh --enforce
npm run interop
