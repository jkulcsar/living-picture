// The S1 gate's comparison with the prototype (PLAN.md §11, S1): "run at the
// prototype's area and with its mulberry32, every family reproduces the
// prototype's polylines from the same seeds, within a tolerance set per
// family from the first run". The prototype itself, gen.js in
// prototypes/generators/ (moved from retraject, unchanged), runs here in
// V8 beside the engine's generator job in WebAssembly, and the two pictures
// are compared at the micrometre: the prototype's millimetres × 1,000
// rounded half up, as the engine rounds, encoded as paths.bin
// (encodePaths) and compared byte for byte, which holds every polyline's
// points, their order and their direction. On a difference the test reports
// the largest deviation and the first path that differs.

import { readFileSync } from "node:fs";
import { beforeAll, describe, expect, it } from "vitest";
import { EngineHost, generatorJobParams, JOB_GENERATOR, type Engine, type GeneratorSource, type Rect } from "../engine/engine.ts";
import { decodePaths, encodePaths, type Path } from "../engine/paths.ts";
import { GENERATORS, innerBox, type ChladniParams, type Polyline } from "../../../prototypes/generators/gen.js";

/**
 * Each family's tolerance, in µm, the most a coordinate may differ from the prototype's rounded to
 * the micrometre. Chladni's is 0: the engine's port measured no deviation and no difference in the
 * polylines on 61 cases natively (the defaults and vary(1…60), crates/engine/src/generators/chladni.rs),
 * and this test finds none on its 49 pictures and 133 seeds in WebAssembly. libm's cos and V8's
 * Math.cos differ in the last bit on about 1 % of the arguments, which moves some coordinates by up
 * to 3·10⁻¹³ mm, never across a micrometre's rounding.
 */
const TOLERANCE_UM = { chladni: 0 } as const;

/** The prototype's area, its innerBox(), in µm: 8 to 452 by 8 to 322 mm. */
const box = innerBox();
const AREA: Rect = { x0: box.x0 * 1000, y0: box.y0 * 1000, x1: box.x1 * 1000, y1: box.y1 * 1000 };

/** The prototype's mode pairs, which its vary draws from: CHLADNI_PAIRS, read from its source (gen.js doesn't export it). */
const PAIRS: [number, number][] = JSON.parse(
  /const CHLADNI_PAIRS = (\[[[\]\d, ]*\]);/.exec(readFileSync(new URL("../../../prototypes/generators/gen.js", import.meta.url), "utf8"))![1],
);

/** Millimetres to micrometres, rounded half up, as the engine's Point::from_mm. */
const um = (mm: number) => Math.floor(mm * 1000 + 0.5);

/** The prototype's polylines at the micrometre, with pen 0 as the engine draws them. */
function toPaths(lines: Polyline[]): Path[] {
  return lines.map((line) => ({ pen: 0, points: Int32Array.from(line.flatMap(([x, y]) => [um(x), um(y)])) }));
}

interface Difference {
  /** Same path count and the same point count in every path. */
  sameTopology: boolean;
  /** The largest |Δx| or |Δy| over the points both have, in µm, and where. */
  deviation: number;
  at?: { path: number; point: number };
  /** The first path whose points differ, or whose point count does. */
  firstPath?: number;
  detail: string;
}

/** How the engine's picture differs from the prototype's; undefined if not at all. */
function difference(engineBin: Uint8Array, prototypeBin: Uint8Array): Difference | undefined {
  if (engineBin.length === prototypeBin.length && engineBin.every((b, i) => b === prototypeBin[i])) return undefined;
  const ours = decodePaths(engineBin);
  const theirs = decodePaths(prototypeBin);
  let deviation = 0;
  let at: Difference["at"];
  let firstPath: number | undefined;
  let sameTopology = ours.length === theirs.length;
  for (let i = 0; i < Math.min(ours.length, theirs.length); i++) {
    const [a, b] = [ours[i].points, theirs[i].points];
    if (a.length !== b.length) sameTopology = false;
    for (let k = 0; k < Math.min(a.length, b.length); k++) {
      const d = Math.abs(a[k] - b[k]);
      if (d > 0) firstPath ??= i;
      if (d > deviation) [deviation, at] = [d, { path: i, point: k >> 1 }];
    }
    if (a.length !== b.length) firstPath ??= i;
  }
  if (ours.length !== theirs.length) firstPath ??= Math.min(ours.length, theirs.length);
  const count = (p: Path[]) => `${p.length} paths, ${p.reduce((n, q) => n + q.points.length / 2, 0)} points`;
  const first =
    firstPath === undefined
      ? "every path's points the same"
      : `the first differing path is ${firstPath} (engine ${(ours[firstPath]?.points.length ?? 0) / 2} points, prototype ${(theirs[firstPath]?.points.length ?? 0) / 2})`;
  const where = at ? ` at path ${at.path}, point ${at.point}` : "";
  return {
    sameTopology,
    deviation,
    at,
    firstPath,
    detail: `engine ${count(ours)}, prototype ${count(theirs)}; largest deviation ${deviation} µm${where}; ${first}`,
  };
}

let engine: Engine;
/** The prototype's pictures as paths.bin, by parameters, each run once. */
const prototypeBins = new Map<string, Uint8Array>();

beforeAll(async () => {
  engine = await (await EngineHost.fromBytes(readFileSync(new URL("../engine/engine.wasm", import.meta.url)))).engine();
});

const key = (p: ChladniParams) => `n ${p.n}, m ${p.m}, levels ${p.levels}`;

function prototypeBin(p: ChladniParams): Uint8Array {
  let bin = prototypeBins.get(key(p));
  if (!bin) prototypeBins.set(key(p), (bin = encodePaths(toPaths(GENERATORS.chladni.run(p)))));
  return bin;
}

/** The engine's generator job at the prototype's area, in one step. */
function engineBin(source: GeneratorSource): Uint8Array {
  const handle = engine.jobStart(JOB_GENERATOR, generatorJobParams(AREA, "chladni", source));
  return engine.jobFinish(handle);
}

/** Fails, saying how, if the engine's picture is outside the family's tolerance of the prototype's. */
function expectPrototypes(what: string, source: GeneratorSource, params: ChladniParams): void {
  const d = difference(engineBin(source), prototypeBin(params));
  if (d === undefined) return;
  const within = d.sameTopology && d.deviation <= TOLERANCE_UM.chladni;
  expect(within, `${what} (${key(params)}): ${d.detail}`).toBe(true);
}

describe("Chladni against the prototype, at its area, to the micrometre", () => {
  it("has the prototype's area and mode pairs", () => {
    expect(AREA).toEqual({ x0: 8_000, y0: 8_000, x1: 452_000, y1: 322_000 });
    expect(PAIRS).toHaveLength(12);
    expect(PAIRS).toContainEqual([3, 10]);
  });

  it("draws the prototype's defaults", () => {
    const ours = engine.generator("chladni", { from: "defaults" });
    expect(ours.values).toEqual(GENERATORS.chladni.defaults);
    expectPrototypes("the defaults", { from: "defaults" }, GENERATORS.chladni.defaults);
  });

  it("draws every pair of the prototype's modes with 5 to 8 levels", () => {
    let cases = 0;
    for (const [n, m] of PAIRS) {
      for (let levels = 5; levels <= 8; levels++) {
        expectPrototypes("values", { from: "values", values: [n, m, levels] }, { n, m, levels });
        cases++;
      }
    }
    expect(cases).toBe(48);
  });

  it("varies as the prototype does, and draws its pictures, for 133 seeds", () => {
    const seeds = [...Array.from({ length: 128 }, (_, i) => i), 1234, 2026, 2 ** 31 - 1, 2 ** 31, 2 ** 32 - 1];
    for (const seed of seeds) {
      const theirs = GENERATORS.chladni.vary(seed);
      const ours = engine.generator("chladni", { from: "seed", seed });
      expect(ours.values, `vary(${seed})`).toEqual(theirs);
      expect(ours.seed).toBe(seed);
      expectPrototypes(`vary(${seed})`, { from: "seed", seed }, theirs);
    }
    // Every picture compared, the 48 above among them: the seeds drew from all 12 pairs.
    expect(new Set(seeds.map((s) => key(GENERATORS.chladni.vary(s)).split(", levels")[0])).size).toBe(12);
  });

  it("reports a deviation and the path it is in", () => {
    const params = { n: 5, m: 8, levels: 5 };
    const paths = decodePaths(prototypeBin(params));
    paths[7].points[2 * 3 + 1] += 1; // one coordinate, 1 µm
    const d = difference(engineBin({ from: "values", values: [5, 8, 5] }), encodePaths(paths));
    expect(d).toMatchObject({ sameTopology: true, deviation: 1, at: { path: 7, point: 3 }, firstPath: 7 });
    paths.splice(4, 1);
    const fewer = difference(engineBin({ from: "values", values: [5, 8, 5] }), encodePaths(paths));
    expect(fewer).toMatchObject({ sameTopology: false, firstPath: 4 });
    expect(fewer?.detail).toMatch(/^engine 199 paths, \d+ points, prototype 198 paths/);
  });
});
