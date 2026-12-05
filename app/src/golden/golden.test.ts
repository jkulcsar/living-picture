// The golden test in V8 (PLAN.md §3): the WebAssembly build computes the
// fingerprint in golden.json, in one go and in steps of two sizes.

import { readFileSync } from "node:fs";
import { expect, it } from "vitest";
import { EngineHost, JOB_COMPOSE, JOB_GOLDEN } from "../engine/engine.ts";
import { runJob } from "../engine/jobs.ts";
import { diff, goldenSizes, runGolden } from "./golden.ts";

it("passes the golden test in V8", async () => {
  const host = await EngineHost.fromBytes(readFileSync(new URL("../engine/engine.wasm", import.meta.url)));
  const report = await runGolden(host);
  for (const check of report.checks) expect.soft(check.ok, `${check.name}: ${check.detail}`).toBe(true);
  expect(report.differences).toEqual([]);
  expect(report.checks.map((c) => c.name)).toEqual([
    "versions",
    "mulberry32 = the prototype's rng",
    "refusals",
    "large buffers in and out",
    "fingerprint in one go",
    "fingerprint in steps of 1000",
    "fingerprint in steps of about 40 ms",
    "cancel",
    "no jobs left",
    "a trap, and a new instance",
  ]);
  expect(report.ok).toBe(true);
}, 60_000);

it("books each part's time under the engine's name for it", async () => {
  // A small job with a picture and a generator picture reports each part in
  // turn, every one with a name of its own, the last "done"; the report's
  // times are those names.
  const host = await EngineHost.fromBytes(readFileSync(new URL("../engine/engine.wasm", import.meta.url)));
  const engine = await host.engine();
  const parts = new Set<number>([0]);
  await runJob(engine, JOB_GOLDEN, goldenSizes(10, 10, 40, 1), { step: 50, onStep: (s) => parts.add(s.part) });
  const sorted = [...parts].sort((a, b) => a - b);
  expect(sorted).toEqual(sorted.map((_, i) => i));
  const names = sorted.map((p) => engine.jobPartName(JOB_GOLDEN, p));
  expect(new Set(names).size).toBe(names.length);
  expect(names.slice(0, 2)).toEqual(["mulberry32", "sin"]);
  expect(names).toContain("chladni: contours");
  expect(names.at(-1)).toBe("done");
  expect(engine.jobPartName(JOB_COMPOSE, 0)).toBe("clip, simplify, cap");
  expect(() => engine.jobPartName(99, 0)).toThrow(/no job kind 99/);
  const report = await runGolden(host);
  const timed = Object.keys(report.ms).filter((k) => names.includes(k));
  expect(timed.sort()).toEqual(names.filter((n) => n !== "done").sort());
}, 60_000);

it("lays out the golden job's sizes in the forms the engine takes", () => {
  const words = (b: Uint8Array) => Array.from(new Uint32Array(b.buffer, b.byteOffset, b.byteLength / 4));
  expect(words(goldenSizes(1, 2))).toEqual([1, 2]);
  expect(words(goldenSizes(1, 2, 3))).toEqual([1, 2, 3]);
  expect(words(goldenSizes(1, 2, undefined, 4))).toEqual([1, 2, 0, 4]);
  expect(words(goldenSizes(1, 2, 3, 0))).toEqual([1, 2, 3, 0]);
});

it("diff names what differs", () => {
  expect(diff({ a: { b: "1", c: [1, 2] } }, { a: { b: "2", c: [1, 3], d: 0 } })).toEqual([
    'fingerprint.a.b: expected "1", got "2"',
    "fingerprint.a.c[1]: expected 2, got 3",
    "fingerprint.a.d: expected undefined, got 0",
  ]);
  expect(diff(null, { x: 1 })).toEqual(['fingerprint: expected null, got {"x":1}']);
});
