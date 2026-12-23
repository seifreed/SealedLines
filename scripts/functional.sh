#!/bin/sh
set -eu
npm run format
npm run lint
npm run build
npm test
node --test verify/verify.test.mjs
npm run accessibility
node scripts/package.test.mjs
node scripts/rebuild.test.mjs
npm run inventory
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo build --workspace --locked
npm run interop
