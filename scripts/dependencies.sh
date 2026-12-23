#!/bin/sh
set -eu
cargo audit
cargo machete
npm audit
npm outdated
npm --prefix verify audit
npm --prefix verify outdated
npm --prefix lint audit
node lint/outdated.mjs
