// The worker's message handling, the client's bookkeeping and the protocol,
// in Node: worker.ts runs in this thread behind a stand-in for `Worker` that
// passes structured clones in later tasks, as a real one does. The bundle,
// `new Worker(new URL(…))` and transfer lists are left to the page in a
// browser (crates/engine/README.md).

import { readFileSync } from "node:fs";
import { beforeAll, expect, it, vi } from "vitest";
import type { EngineClient } from "./engine/client.ts";
import { ABI, JOB_GOLDEN } from "./engine/engine.ts";
import type { Reply, Request } from "./engine/protocol.ts";

vi.mock("./engine/engine.wasm?url", () => ({ default: "/assets/engine.wasm" }));

const sizes = (m: number, s: number) => new Uint8Array(new Uint32Array([m, s]).buffer);
let client: EngineClient;

beforeAll(async () => {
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
  client = new (await import("./engine/client.ts")).EngineClient();
});

it("answers a version request", async () => {
  expect((await client.version()).abi).toBe(ABI);
});

it("runs a job to its result, with progress", async () => {
  let steps = 0;
  const out = await client.job(JOB_GOLDEN, sizes(1_001, 1_237), () => steps++).result;
  expect(JSON.parse(new TextDecoder().decode(out)).mulberry32.count).toBe(1_001);
  expect(steps).toBeGreaterThan(0);
});

it("cancels a running job by a message, and answers the next request", async () => {
  let steps = 0;
  const job = client.job(JOB_GOLDEN, sizes(50_000_000, 50_000_000), () => steps++);
  const due = performance.now() + 100;
  setTimeout(() => job.cancel(), 100);
  await expect(job.result).rejects.toMatchObject({ name: "AbortError" });
  expect(performance.now() - due).toBeLessThan(250);
  expect(steps).toBeGreaterThan(0);
  expect((await client.version()).abi).toBe(ABI);
});

it("passes an engine refusal on as an error", async () => {
  await expect(client.job(JOB_GOLDEN, new Uint8Array(4)).result).rejects.toThrow(/0, 8 or 12 bytes/);
});

it("runs the golden test, posting each check and naming the files it runs from", async () => {
  const posted: string[] = [];
  const report = await client.golden((check) => posted.push(check.name));
  expect(report.ok).toBe(true);
  expect(posted).toEqual(report.checks.map((c) => c.name));
  expect(report.assets).toEqual(["/assets/worker.js", "/assets/engine.wasm"]);
}, 30_000);
