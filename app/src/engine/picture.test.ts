// The picture calls of engine-wasm's ABI, in V8: the compose job, the budget,
// the ink preview and captions, with paths.bin from TypeScript.

import { readFileSync } from "node:fs";
import { beforeAll, describe, expect, it } from "vitest";
import { rng } from "../golden/mulberry32.ts";
import { composeParams, EngineError, EngineHost, JOB_COMPOSE, type Engine } from "./engine.ts";
import { runJob } from "./jobs.ts";
import { decodePaths, encodePaths, type Path } from "./paths.ts";

let engine: Engine;

beforeAll(async () => {
  const host = await EngineHost.fromBytes(readFileSync(new URL("./engine.wasm", import.meta.url)));
  engine = await host.engine();
});

/** The A3 profile's rectangles, in µm (crates/engine/src/profile.rs). */
const PICTURE = { x0: 8_000, y0: 8_000, x1: 412_000, y1: 289_000 };
const CAPTION = { x0: 8_000, y0: 290_000, x1: 412_000, y1: 295_000 };
const PAPER = [248, 247, 243, 255];

/** Random smooth walks, some starting outside the picture, two pens. */
function walks(count: number, seed: number): Path[] {
  const r = rng(seed);
  const paths: Path[] = [];
  for (let i = 0; i < count; i++) {
    let x = -20 + r() * 460;
    let y = -20 + r() * 337;
    let angle = r() * 2 * Math.PI;
    const n = 10 + Math.floor(r() * 90);
    const points = new Int32Array(2 * n);
    for (let k = 0; k < n; k++) {
      points[2 * k] = Math.round(x * 1000);
      points[2 * k + 1] = Math.round(y * 1000);
      angle += (r() - 0.5) * 0.6;
      x += Math.cos(angle) * (0.3 + r());
      y += Math.sin(angle) * (0.3 + r());
    }
    paths.push({ pen: i % 4 === 3 ? 1 : 0, points });
  }
  return paths;
}

const inside = (p: Path, r: typeof PICTURE) => {
  for (let k = 0; k < p.points.length; k += 2) {
    const [x, y] = [p.points[k], p.points[k + 1]];
    if (x < r.x0 || x > r.x1 || y < r.y0 || y > r.y1) return false;
  }
  return true;
};

const length = (paths: Path[]) => {
  let mm = 0;
  for (const p of paths) {
    for (let k = 2; k < p.points.length; k += 2) {
      mm += Math.hypot(p.points[k] - p.points[k - 2], p.points[k + 1] - p.points[k - 1]) / 1000;
    }
  }
  return mm;
};

describe("the picture calls", () => {
  const picture = encodePaths(walks(400, 7));

  it("composes a picture as a job, to the same bytes at any step size", async () => {
    const caption = engine.caption("a test, seed 7");
    const params = composeParams(picture, caption);
    const results = [];
    for (const step of [1, 13, 1_000, 1_000_000]) results.push(await runJob(engine, JOB_COMPOSE, params, { step }));
    for (const r of results) expect(r).toEqual(results[0]);
    const composed = decodePaths(results[0]);
    expect(composed.length).toBeGreaterThan(100);
    // Every point is in the picture or, for the caption, in its box.
    for (const p of composed) expect(inside(p, PICTURE) || inside(p, CAPTION), JSON.stringify([...p.points])).toBe(true);
    // Pens are drawn one after the other.
    const pens = composed.map((p) => p.pen);
    expect(pens).toEqual([...pens].sort((a, b) => a - b));
    expect(engine.jobs()).toBe(0);
  });

  it("drops a cancelled compose job", async () => {
    const controller = new AbortController();
    const run = runJob(engine, JOB_COMPOSE, composeParams(picture), {
      step: 1,
      signal: controller.signal,
      onStep: () => controller.abort(),
    });
    await expect(run).rejects.toMatchObject({ name: "AbortError" });
    expect(engine.jobs()).toBe(0);
  });

  it("gives a picture's budget", async () => {
    const composed = await runJob(engine, JOB_COMPOSE, composeParams(picture));
    const paths = decodePaths(composed);
    const b = engine.budget(composed);
    expect(b.lifts).toBe(paths.length);
    expect(b.draw_mm).toBeCloseTo(length(paths), 6);
    // Separate sums: they add up to the planner's clock within rounding.
    expect(b.seconds).toBeCloseTo(b.draw_s + b.travel_s + b.pen_s, 6);
    expect(b.minutes).toBeCloseTo(b.seconds / 60, 12);
    // Pen down at no more than 50 mm/s, pen up at no more than 60 mm/s; 0.24 s a lift.
    expect(b.draw_s).toBeGreaterThan(b.draw_mm / 50);
    expect(b.travel_s).toBeGreaterThan(b.travel_mm / 60);
    expect(b.pen_s).toBeCloseTo(0.24 * b.lifts, 9);
    expect(engine.budget(encodePaths([]))).toMatchObject({ lifts: 0, draw_mm: 0 });
  });

  it("previews the ink", async () => {
    const blank = engine.ink(encodePaths([]), 1);
    expect([blank.width, blank.height]).toEqual([420, 297]);
    for (let i = 0; i < blank.rgba.length; i += 4) {
      if ([0, 1, 2, 3].some((c) => blank.rgba[i + c] !== PAPER[c])) throw new Error(`pixel ${i / 4} isn't paper`);
    }
    const composed = await runJob(engine, JOB_COMPOSE, composeParams(picture));
    const inked = engine.ink(composed, 2);
    expect([inked.width, inked.height]).toEqual([840, 594]);
    let darker = 0;
    for (let i = 0; i < inked.rgba.length; i += 4) {
      if (inked.rgba[i] < PAPER[0]) darker++;
      expect(inked.rgba[i + 3]).toBe(255);
    }
    expect(darker).toBeGreaterThan(1_000);
  });

  it("sets captions in their box", () => {
    const a = engine.caption("Chladni n 3 m 7, seed 42, 2026-12-04");
    expect(engine.caption("Chladni n 3 m 7, seed 42, 2026-12-04")).toEqual(a);
    const strokes = decodePaths(a);
    expect(strokes.length).toBeGreaterThan(30);
    for (const p of strokes) expect(inside(p, CAPTION)).toBe(true);
    // Anything outside ASCII still draws (as '?').
    expect(decodePaths(engine.caption("Kármán ✓")).length).toBeGreaterThan(0);
    expect(decodePaths(engine.caption(""))).toEqual([]);
  });

  it("refuses what isn't a picture, and stays alive", () => {
    expect(() => engine.budget(new Uint8Array([1, 2, 3]))).toThrow(EngineError);
    expect(() => engine.jobStart(JOB_COMPOSE, new Uint8Array(2))).toThrow(EngineError);
    expect(() => engine.jobStart(JOB_COMPOSE, composeParams(new Uint8Array(20)))).toThrow(/paths\.bin/);
    // A pen the profile doesn't have.
    const pen7 = encodePaths([{ pen: 7, points: new Int32Array([10_000, 10_000, 20_000, 20_000]) }]);
    expect(() => engine.jobStart(JOB_COMPOSE, composeParams(pen7))).toThrow(/pen 7/);
    expect(() => engine.ink(picture, 0)).toThrow(EngineError);
    expect(() => engine.ink(picture, 1_000)).toThrow(EngineError);
    expect(() => engine.ink(picture, 1.9)).toThrow(RangeError);
    expect(() => engine.ink(picture, 2 ** 32 + 1)).toThrow(RangeError);
    expect(engine.version().abi).toBe(2);
  });
});
