#!/usr/bin/env bash
# Builds the website, with the live demo, into dist/site. Needs Node, wasm-bindgen and the wasm32 target.
set -euo pipefail
cd "$(dirname "$0")/.."
target="${CARGO_TARGET_DIR:-target}"
cargo build --locked --profile web -p tactical-board --target wasm32-unknown-unknown
node site/build.mjs
wasm-bindgen --target web --no-typescript --out-dir dist/site/demo --out-name app "$target/wasm32-unknown-unknown/web/tactical-board.wasm"
