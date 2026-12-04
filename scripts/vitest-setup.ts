// vitest's global setup: builds engine-wasm, so the tests that load
// app/src/engine/engine.wasm get the current engine.

import { execFileSync } from "node:child_process";
import { fileURLToPath } from "node:url";

export default function setup(): void {
  execFileSync(fileURLToPath(new URL("./build-wasm.sh", import.meta.url)), { stdio: "inherit" });
}
