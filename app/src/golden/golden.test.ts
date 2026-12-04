// The golden test in V8 (PLAN.md §3): the WebAssembly build computes the
// fingerprint in golden.json, in one go and in steps of two sizes.

import { readFileSync } from "node:fs";
import { expect, it } from "vitest";
import { EngineHost } from "../engine/engine.ts";
import { diff, runGolden } from "./golden.ts";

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

it("diff names what differs", () => {
  expect(diff({ a: { b: "1", c: [1, 2] } }, { a: { b: "2", c: [1, 3], d: 0 } })).toEqual([
    'fingerprint.a.b: expected "1", got "2"',
    "fingerprint.a.c[1]: expected 2, got 3",
    "fingerprint.a.d: expected undefined, got 0",
  ]);
  expect(diff(null, { x: 1 })).toEqual(['fingerprint: expected null, got {"x":1}']);
});
