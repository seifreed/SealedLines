#!/bin/sh
set -eu
npm run format
npm run build
npm test
node --test verify/verify.test.mjs
npm run accessibility
node scripts/package.test.mjs
node scripts/rebuild.test.mjs
npm run inventory
cargo fmt --all -- --check
sh scripts/clippy.sh
cargo test --workspace --locked
cargo build --workspace --locked
sh scripts/architecture.sh
npm run interop
