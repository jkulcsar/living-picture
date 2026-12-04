#!/bin/bash
# Builds engine-wasm for the browser and puts it where the app and the tests
# load it: app/src/engine/engine.wasm (not in git).
set -euo pipefail
cd "$(dirname "$0")/.."
export PATH="$HOME/.cargo/bin:$PATH"
cargo build --release -q -p engine-wasm --target wasm32-unknown-unknown
built=target/wasm32-unknown-unknown/release/engine_wasm.wasm
# Copied only when it changed, so a running dev server doesn't reload for nothing.
cmp -s "$built" app/src/engine/engine.wasm || cp "$built" app/src/engine/engine.wasm
