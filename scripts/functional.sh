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
cargo test --workspace --locked
cargo build --workspace --locked
sh scripts/architecture.sh --enforce
npm run interop
