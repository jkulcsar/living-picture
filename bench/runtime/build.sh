#!/bin/sh
# Builds the TypeScript bundle and the Rust binaries (Mac and Pi 1) into dist/.
set -e
cd "$(dirname "$0")"
export PATH="$HOME/.cargo/bin:$PATH"
mkdir -p dist
npx esbuild ts/main.ts --bundle --platform=node --target=node22 --format=esm --log-level=warning --outfile=dist/bench.mjs
(cd rust && cargo build --release -q && cargo zigbuild --release -q --target arm-unknown-linux-gnueabihf.2.36)
cp rust/target/release/lp-bench dist/lp-bench-mac
cp rust/target/arm-unknown-linux-gnueabihf/release/lp-bench dist/lp-bench-armv6
ls -l dist
