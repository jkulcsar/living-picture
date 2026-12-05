// The generator calls of engine-wasm's ABI, in V8: lp_generator, the
// generator job, and the A3 rectangles the app takes from the engine's
// profile. The comparison with the prototype is app/src/golden/prototype.test.ts.

import { readFileSync } from "node:fs";
import { beforeAll, describe, expect, it } from "vitest";
import {
  A3,
  composeParams,
  EngineError,
  EngineHost,
  FAMILIES,
  GENERATOR_PART_STRIDE,
  generatorInput,
  generatorJobParams,
  JOB_COMPOSE,
  JOB_GENERATOR,
  type Engine,
  type Rect,
} from "./engine.ts";
import { runJob } from "./jobs.ts";
import { decodePaths, encodePaths, type Path } from "./paths.ts";

let engine: Engine;

beforeAll(async () => {
  engine = await (await EngineHost.fromBytes(readFileSync(new URL("./engine.wasm", import.meta.url)))).engine();
});

function bounds(paths: Path[]): Rect {
  const b = { x0: Infinity, y0: Infinity, x1: -Infinity, y1: -Infinity };
  for (const p of paths) {
    for (let k = 0; k < p.points.length; k += 2) {
      b.x0 = Math.min(b.x0, p.points[k]);
      b.x1 = Math.max(b.x1, p.points[k]);
      b.y0 = Math.min(b.y0, p.points[k + 1]);
      b.y1 = Math.max(b.y1, p.points[k + 1]);
    }
  }
  return b;
}

describe("lp_generator", () => {
  it("describes a family: its parameters, their ranges, the defaults and the label", () => {
    expect(engine.generator("chladni", { from: "defaults" })).toEqual({
      family: "chladni",
      index: 0,
      params: [
        { name: "n", min: 1, max: 20, whole: true },
        { name: "m", min: 1, max: 20, whole: true },
        { name: "levels", min: 0, max: 20, whole: true },
      ],
      values: { n: 3, m: 7, levels: 7 },
      seed: null,
      label: "Chladni, modes n = 3, m = 7, 15 contour levels",
    });
    // Every family the app knows is the engine's, in its order.
    FAMILIES.forEach((f, i) => expect(engine.generator(i, { from: "defaults" }).family).toBe(f));
    expect(() => engine.generator(FAMILIES.length, { from: "defaults" })).toThrow(/no generator family 1; the families are 0 chladni/);
  });

  it("varies by a seed, and checks values", () => {
    expect(engine.generator("chladni", { from: "seed", seed: 1 })).toMatchObject({
      values: { n: 5, m: 8, levels: 5 },
      seed: 1,
      label: "Chladni, modes n = 5, m = 8, 11 contour levels",
    });
    expect(engine.generator("chladni", { from: "seed", seed: 2 ** 32 - 1 }).values).toEqual({ n: 5, m: 9, levels: 5 });
    expect(engine.generator("chladni", { from: "values", values: [1, 2, 0] })).toMatchObject({
      values: { n: 1, m: 2, levels: 0 },
      seed: null,
      label: "Chladni, modes n = 1, m = 2, 1 contour level",
    });
  });

  it("refuses values the family refuses, saying why, and stays alive", () => {
    const values = (v: number[]) => () => engine.generator("chladni", { from: "values", values: v });
    expect(values([4, 4, 7])).toThrow(new EngineError("n = m = 4: equal modes cancel everywhere, so there is no figure"));
    expect(values([3, 21, 7])).toThrow(/^m = 21: it takes 1 to 20$/);
    expect(values([3, 7, 2.5])).toThrow(/^levels = 2.5: it takes a whole number from 0 to 20$/);
    expect(values([3, 7, NaN])).toThrow(/levels = NaN/);
    expect(values([3, 7])).toThrow(/an f64 for each of n, m, levels; got 16 bytes/);
    // What TypeScript refuses before the engine sees it: a seed that isn't a u32 would arrive wrapped.
    expect(() => engine.generator("chladni", { from: "seed", seed: 2 ** 32 })).toThrow(RangeError);
    expect(() => engine.generator("chladni", { from: "seed", seed: 1.5 })).toThrow(RangeError);
    expect(() => generatorInput("cylinder" as never, { from: "defaults" })).toThrow(RangeError);
    expect(engine.dead).toBe(false);
  });

  it("lays out a generator as the ABI takes it", () => {
    const words = (b: Uint8Array) => Array.from(new Uint32Array(b.buffer, b.byteOffset, 2));
    expect(generatorInput("chladni", { from: "defaults" })).toHaveLength(8);
    expect(Array.from(new Uint32Array(generatorInput(0, { from: "seed", seed: 42 }).buffer))).toEqual([0, 1, 42]);
    const v = generatorInput("chladni", { from: "values", values: [3, 7, 0.5] });
    expect(words(v)).toEqual([0, 2]);
    expect(Array.from(new Float64Array(v.buffer, 8))).toEqual([3, 7, 0.5]);
    const job = generatorJobParams({ x0: -1, y0: 2, x1: 3, y1: 4 }, "chladni", { from: "defaults" });
    expect(Array.from(new Int32Array(job.buffer))).toEqual([-1, 2, 3, 4, 0, 0]);
    expect(() => generatorJobParams({ x0: 0.5, y0: 0, x1: 1, y1: 1 }, "chladni", { from: "defaults" })).toThrow(RangeError);
    expect(() => generatorJobParams({ x0: 0, y0: 0, x1: 2 ** 31, y1: 1 }, "chladni", { from: "defaults" })).toThrow(RangeError);
  });
});

describe("the generator job", () => {
  it("draws the same paths at any step size, naming its parts", async () => {
    const params = generatorJobParams(A3.picture, "chladni", { from: "seed", seed: 4 });
    const results: Uint8Array[] = [];
    const names = new Set<string>();
    for (const step of [1, 37, 1_000, 2 ** 31]) {
      results.push(
        await runJob(engine, JOB_GENERATOR, params, { step, onStep: (s) => names.add(engine.jobPartName(JOB_GENERATOR, s.part)) }),
      );
    }
    for (const r of results) expect(r).toEqual(results[0]);
    expect([...names]).toEqual(["values", "contours", "done"]);
    const paths = decodePaths(results[0]);
    expect(paths.length).toBeGreaterThan(100);
    expect(paths.every((p) => p.pen === 0)).toBe(true);
    // The family's lines reach the area's edges.
    expect(bounds(paths)).toEqual(A3.picture);
    expect(engine.jobs()).toBe(0);
  });

  it("names parts by family", () => {
    expect(engine.jobPartName(JOB_GENERATOR, 1)).toBe("contours");
    expect(() => engine.jobPartName(JOB_GENERATOR, GENERATOR_PART_STRIDE * FAMILIES.length)).toThrow(/generator family 1/);
  });

  it("refuses an area out of range and bad generators", () => {
    const start = (area: Rect, values: number[]) => () =>
      engine.jobStart(JOB_GENERATOR, generatorJobParams(area, "chladni", { from: "values", values }));
    expect(start({ x0: 0, y0: 0, x1: 5_000, y1: 100_000 }, [3, 7, 7])).toThrow(
      /^the area, 5 by 100 mm from \(0, 0\) mm: a generator takes 10 to 1200 mm a side/,
    );
    expect(start(A3.picture, [7, 7, 7])).toThrow(/n = m = 7/);
    expect(() => engine.jobStart(JOB_GENERATOR, new Uint8Array(15))).toThrow(/its area in µm, then a generator; got 15 bytes/);
    expect(engine.jobs()).toBe(0);
  });

  it("drops a cancelled job", async () => {
    const controller = new AbortController();
    const run = runJob(engine, JOB_GENERATOR, generatorJobParams(A3.picture, "chladni", { from: "defaults" }), {
      step: 5,
      signal: controller.signal,
      onStep: (s) => s.done > 50 && controller.abort(),
    });
    await expect(run).rejects.toMatchObject({ name: "AbortError" });
    expect(engine.jobs()).toBe(0);
  });
});

describe("the A3 profile's rectangles", () => {
  it("are the engine's: the ink preview's sheet, and the picture the composer clips to", async () => {
    const blank = engine.ink(encodePaths([]), 1);
    expect([blank.width, blank.height]).toEqual([A3.area.x1 / 1000, A3.area.y1 / 1000]);
    // A figure over the whole sheet, composed: clipped to exactly the profile's picture.
    const raw = await runJob(engine, JOB_GENERATOR, generatorJobParams(A3.area, "chladni", { from: "defaults" }));
    expect(bounds(decodePaths(raw))).toEqual(A3.area);
    const composed = decodePaths(await runJob(engine, JOB_COMPOSE, composeParams(raw)));
    expect(bounds(composed)).toEqual(A3.picture);
  });

  it("are the engine's: the caption's box", () => {
    // Captions are set in the box, flush right; descenders reach its foot, a long one nearly its left.
    const of = (text: string) => bounds(decodePaths(engine.caption(text)));
    const descenders = of("Wy|gjpq_^");
    expect([descenders.x1, descenders.y1]).toEqual([A3.caption.x1, A3.caption.y1]);
    for (const text of ["a", "Chladni, modes n = 3, m = 7, 15 contour levels, 2026-12-04", "{".repeat(1024)]) {
      const b = of(text);
      expect(b.x0 >= A3.caption.x0 && b.y0 >= A3.caption.y0 && b.x1 <= A3.caption.x1 && b.y1 <= A3.caption.y1, text).toBe(true);
    }
    expect(of("{".repeat(1024)).x0).toBeLessThan(A3.caption.x0 + 1_000);
    expect(A3.caption.y0).toBeGreaterThan(A3.picture.y1);
  });

  it("give a budget with the ledger: the cap holds every cell", async () => {
    const raw = await runJob(engine, JOB_GENERATOR, generatorJobParams(A3.picture, "chladni", { from: "defaults" }));
    const composed = await runJob(engine, JOB_COMPOSE, composeParams(raw));
    const b = engine.budget(composed);
    expect(b.lifts).toBe(decodePaths(composed).length);
    expect(b.fullest_cell).toBeGreaterThan(0.1);
    expect(b.fullest_cell).toBeLessThanOrEqual(1);
    expect(b.cells_over).toBe(0);
    // The raw figure isn't held to the cap; the budget measures it all the same.
    expect(engine.budget(raw).cells_over).toBe(0);
  });
});
