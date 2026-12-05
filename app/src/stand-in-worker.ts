// For tests in Node: the engine's worker (worker.ts) in this thread, behind
// a stand-in for `Worker` that passes structured clones in later tasks, as a
// real one does, and an EngineClient talking to it. The bundle,
// `new Worker(new URL(…))` and transfer lists are left to the page in a
// browser (crates/engine/README.md).
//
// The test file mocks the engine's URL itself, since vi.mock is hoisted
// only there:
//
//   vi.mock("./engine/engine.wasm?url", () => ({ default: "/assets/engine.wasm" }));

import { readFileSync } from "node:fs";
import { vi } from "vitest";
import type { EngineClient } from "./engine/client.ts";
import type { Reply, Request } from "./engine/protocol.ts";

/** Starts the worker and returns a client of it. Once per test file: the worker module runs once. */
export async function standInClient(): Promise<EngineClient> {
  let page: { onmessage: ((event: { data: Reply }) => void) | null } | undefined;
  // The worker's side: its global scope.
  const scope = {
    location: new URL("https://lp.test/assets/worker.js"),
    onmessage: null as ((event: { data: Request }) => void) | null,
    postMessage: (reply: Reply) => void setTimeout(() => page?.onmessage?.({ data: structuredClone(reply) }), 0),
  };
  class StandInWorker {
    onmessage: ((event: { data: Reply }) => void) | null = null;
    onerror: unknown = null;
    constructor() {
      page = this;
    }
    postMessage(request: Request) {
      setTimeout(() => scope.onmessage?.({ data: structuredClone(request) }), 0);
    }
  }
  vi.stubGlobal("self", scope);
  vi.stubGlobal("location", scope.location);
  vi.stubGlobal("Worker", StandInWorker);
  vi.stubGlobal(
    "fetch",
    async () =>
      new Response(readFileSync(new URL("./engine/engine.wasm", import.meta.url)), {
        headers: { "content-type": "application/wasm" },
      }),
  );
  await import("./worker.ts");
  return new (await import("./engine/client.ts")).EngineClient();
}
