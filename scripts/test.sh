#!/bin/bash
# Every test in one command (PLAN.md §11, S1): Rust, the golden test natively
# and through WebAssembly in V8 and in WebKit (Safari's engine, in the built
# app's worker), vitest (with the generators against their prototype), the
# type check, a smoke test of the page drawing Chladni figures in WebKit,
# and the bridge's Python tests. The
# golden test's other targets: scripts/golden-pi.sh for the Pi, and the
# engine check page for Safari on the phone (crates/engine/README.md).
#
# The bridge's 9 end-to-end tests need websockets and skip themselves
# without it: LP_BRIDGE_PYTHON=/tmp/bridge-venv/bin/python runs them too
# (pi/bridge/README.md).
set -euo pipefail
cd "$(dirname "$0")/.."
export PATH="$HOME/.cargo/bin:$PATH"

step() { printf '\n== %s\n' "$*"; }

step "rustfmt"
cargo fmt --all --check
step "clippy, native"
cargo clippy --workspace --all-targets --quiet -- -D warnings
step "clippy, WebAssembly"
cargo clippy -p engine -p engine-wasm --target wasm32-unknown-unknown --quiet -- -D warnings
step "cargo test (debug build)"
cargo test --workspace --quiet
step "the golden test, native release build"
cargo run --release --quiet -p lp -- golden
step "a new fingerprint has a new engine version"
node scripts/golden-version.mjs
step "vitest: the golden test in V8, and the TypeScript modules"
npx vitest run
step "type check"
npx tsc --noEmit -p .
step "the app's build (into target/app-check, not dist/app, which npm run serve may be serving), the golden test in WebKit, and Chladni end to end in WebKit at a phone's size"
node scripts/golden-webkit.ts
step "the bridge's Python tests"
(cd pi/bridge && "${LP_BRIDGE_PYTHON:-python3}" -B -m unittest discover -s tests)

printf '\nEvery test passed.\n'
