// The client when its worker fails to start: every request fails, at once.

import { beforeAll, expect, it, vi } from "vitest";
import type { EngineClient } from "./client.ts";

let client: EngineClient;
let fail: () => void = () => {};

beforeAll(async () => {
  // A worker that never answers, and whose script fails to load.
  class BrokenWorker {
    onmessage: unknown = null;
    onerror: ((event: { message: string }) => void) | null = null;
    constructor() {
      fail = () => this.onerror?.({ message: "" });
    }
    postMessage() {}
  }
  vi.stubGlobal("Worker", BrokenWorker);
  client = new (await import("./client.ts")).EngineClient();
});

it("rejects requests pending at the failure and every one after it", async () => {
  const before = client.version();
  fail();
  await expect(before).rejects.toThrow(/failed to start/);
  await expect(client.version()).rejects.toThrow(/failed to start/);
  await expect(client.golden()).rejects.toThrow(/failed to start/);
  await expect(client.job(1).result).rejects.toThrow(/failed to start/);
  await expect(client.generator("chladni", { from: "defaults" })).rejects.toThrow(/failed to start/);
  await expect(client.caption("a")).rejects.toThrow(/failed to start/);
  await expect(client.budget(new Uint8Array(0))).rejects.toThrow(/failed to start/);
  await expect(client.ink(new Uint8Array(0), 1)).rejects.toThrow(/failed to start/);
});
