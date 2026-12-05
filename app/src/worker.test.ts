// The worker's message handling, the client's bookkeeping and the protocol,
// in Node: worker.ts runs in this thread behind a stand-in for `Worker`
// (stand-in-worker.ts).

import { beforeAll, expect, it, vi } from "vitest";
import type { EngineClient } from "./engine/client.ts";
import { A3, ABI, composeParams, GENERATOR_PART_STRIDE, generatorJobParams, JOB_COMPOSE, JOB_GENERATOR, JOB_GOLDEN } from "./engine/engine.ts";
import type { JobProgress } from "./engine/protocol.ts";
import { decodePaths } from "./engine/paths.ts";
import { standInClient } from "./stand-in-worker.ts";

vi.mock("./engine/engine.wasm?url", () => ({ default: "/assets/engine.wasm" }));

const sizes = (m: number, s: number) => new Uint8Array(new Uint32Array([m, s]).buffer);
let client: EngineClient;

beforeAll(async () => {
  client = await standInClient();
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
  await expect(client.job(JOB_GOLDEN, new Uint8Array(4)).result).rejects.toThrow(/0, 8, 12 or 16 bytes/);
});

it("describes a generator, and passes its refusal on", async () => {
  const info = await client.generator("chladni", { from: "seed", seed: 2 });
  expect(info).toMatchObject({ family: "chladni", values: { n: 2, m: 9, levels: 6 }, seed: 2 });
  expect(info.params.map((p) => p.name)).toEqual(["n", "m", "levels"]);
  await expect(client.generator("chladni", { from: "values", values: [6, 6, 1] })).rejects.toThrow(
    /^EngineError: n = m = 6: equal modes cancel everywhere/,
  );
  // TypeScript's own refusal comes back as an error too, and the worker carries on.
  await expect(client.generator("chladni", { from: "seed", seed: -1 })).rejects.toThrow(/^RangeError: a seed/);
  expect((await client.version()).abi).toBe(ABI);
});

it("runs a generator job with its parts in the progress, then a caption, the budget and the ink", async () => {
  const progress: JobProgress[] = [];
  const raw = await client.job(JOB_GENERATOR, generatorJobParams(A3.picture, "chladni", { from: "defaults" }), (p) =>
    progress.push(p),
  ).result;
  expect(decodePaths(raw).length).toBe(198);
  // Chladni is family 0: its parts as they are, values (0) then contours (1), then done (2). A step
  // reports the part its next unit belongs to, so the first step, all of the values, reports 1.
  const parts = [...new Set(progress.map((p) => p.part))];
  expect(parts).toEqual([1, 2]);
  expect(parts.every((p) => p < GENERATOR_PART_STRIDE)).toBe(true);
  expect(progress.at(-1)).toMatchObject({ done: progress.at(-1)!.total, name: "done" });
  expect(progress.map((p) => p.name)).toContain("done");
  expect(progress.find((p) => p.part === 1)?.name).toBe("contours");

  const caption = await client.caption("Chladni, seed 1, 2026-12-04");
  expect(decodePaths(caption).length).toBeGreaterThan(20);
  const composed = await client.job(JOB_COMPOSE, composeParams(raw, caption)).result;
  const budget = await client.budget(composed);
  expect(budget.lifts).toBe(decodePaths(composed).length);
  expect(budget.cells_over).toBe(0);
  expect(budget.fullest_cell).toBeGreaterThan(0);
  const ink = await client.ink(composed, 2);
  expect([ink.width, ink.height]).toEqual([840, 594]);
  // Its own buffer, from byte 0, as ImageData takes it.
  expect(ink.rgba).toBeInstanceOf(Uint8ClampedArray);
  expect([ink.rgba.byteOffset, ink.rgba.byteLength, ink.rgba.buffer.byteLength]).toEqual([0, 4 * 840 * 594, 4 * 840 * 594]);
  // Opaque everywhere, mostly paper, with ink: an image of zeros, or of nothing but paper, fails.
  expect(ink.rgba.every((v, i) => i % 4 !== 3 || v === 255)).toBe(true);
  const dark = ink.rgba.filter((v, i) => i % 4 === 0 && v < 200).length;
  expect(dark).toBeGreaterThan(1_000);
  expect(dark).toBeLessThan((840 * 594) / 2);
  await expect(client.ink(composed, 5)).rejects.toThrow(/1 to 4 pixels per mm/);
  await expect(client.budget(new Uint8Array(3))).rejects.toThrow(/paths\.bin/);
});

it("runs the golden test, posting each check and naming the files it runs from", async () => {
  const posted: string[] = [];
  const report = await client.golden((check) => posted.push(check.name));
  expect(report.ok).toBe(true);
  expect(posted).toEqual(report.checks.map((c) => c.name));
  expect(report.assets).toEqual(["/assets/worker.js", "/assets/engine.wasm"]);
}, 30_000);
