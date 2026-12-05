// The drawing pipeline (draw.ts) through the engine's worker, in Node: every
// stage, in order, timed; the raw lines before the ink, for the picture's
// rectangle; the ink of the composed picture; cancels at every stage;
// errors; the progress bar's scale.

import { afterEach, beforeAll, describe, expect, it, vi } from "vitest";
import {
  captionText,
  drawPicture,
  drawProgress,
  inkPxPerMm,
  localDate,
  MAX_INK_PX_PER_MM,
  MAX_SEED,
  readSeed,
  STAGES,
  type DrawRequest,
  type Stage,
} from "./draw.ts";
import type { EngineClient, RunningJob } from "./engine/client.ts";
import { A3, EngineHost, type GeneratorInfo, type InkPreview, type Rect } from "./engine/engine.ts";
import { decodePaths, type Path } from "./engine/paths.ts";
import { standInClient } from "./stand-in-worker.ts";

vi.mock("./engine/engine.wasm?url", () => ({ default: "/assets/engine.wasm" }));

let client: EngineClient;
/** The worker's engine host, to count the jobs alive in its instance. */
let host: Promise<EngineHost>;

beforeAll(async () => {
  const fromUrl = vi.spyOn(EngineHost, "fromUrl");
  client = await standInClient();
  host = fromUrl.mock.results[0].value;
});
afterEach(() => void vi.restoreAllMocks());

const liveJobs = async () => (await (await host).engine()).jobs();

/** Counts the jobs the pipeline starts in the worker and the cancels it sends them. */
function watchJobs() {
  const seen = { started: 0, cancelled: 0 };
  const job = client.job.bind(client);
  vi.spyOn(client, "job").mockImplementation((...args: Parameters<EngineClient["job"]>): RunningJob => {
    seen.started++;
    const running = job(...args);
    return { result: running.result, cancel: () => (seen.cancelled++, running.cancel()) };
  });
  return seen;
}

function bounds(paths: Path[]): Rect {
  const b = { x0: Infinity, y0: Infinity, x1: -Infinity, y1: -Infinity };
  for (const { points } of paths) {
    for (let k = 0; k < points.length; k += 2) {
      [b.x0, b.x1] = [Math.min(b.x0, points[k]), Math.max(b.x1, points[k])];
      [b.y0, b.y1] = [Math.min(b.y0, points[k + 1]), Math.max(b.y1, points[k + 1])];
    }
  }
  return b;
}

/** The ink preview's pixels in a rectangle (µm) darker than the paper (248, 247, 243). */
function inkIn(ink: InkPreview, pxPerMm: number, r: Rect): number {
  const px = (um: number) => Math.round((um / 1000) * pxPerMm);
  let dark = 0;
  for (let y = px(r.y0); y < px(r.y1); y++) {
    for (let x = px(r.x0); x < px(r.x1); x++) if (ink.rgba[4 * (y * ink.width + x)] < 235) dark++;
  }
  return dark;
}

/** The densest Chladni figure: its jobs take long enough to cancel in. */
const dense = { family: "chladni", source: { from: "values", values: [19, 20, 20] }, date: "2026-12-04", pxPerMm: 1 } as const;

describe("drawPicture", () => {
  it("draws the raw lines first, then the ink, and times each stage from the click", async () => {
    const events: string[] = [];
    const stages: string[] = [];
    const t0 = performance.now();
    const request: DrawRequest = {
      family: "chladni",
      source: { from: "seed", seed: 1 },
      date: "2026-12-04",
      pxPerMm: 1,
      t0,
      onStage: (stage) => stages.push(stage),
      onProgress: (stage, p) => events.at(-1) !== `${stage} ${p.part}` && events.push(`${stage} ${p.part}`),
      onRaw: (paths, info) => {
        events.push(`raw ${paths.length} ${info.label}`);
        rawBounds = bounds(paths);
      },
      onInk: (ink, caption) => {
        events.push(`ink ${ink.width}×${ink.height} ${caption}`);
        captionInk = inkIn(ink, 1, A3.caption);
      },
    };
    let rawBounds: Rect | undefined;
    let captionInk = 0;
    const r = await drawPicture(client, request);
    // The figure is made for the picture's rectangle, as lp gen and the golden test make it, and
    // reaches its edges; not for the sheet.
    expect(rawBounds).toEqual(A3.picture);
    // The ink preview is the composed picture's: the caption is inked in its box, below the picture.
    expect(captionInk).toBeGreaterThan(20);
    const label = "Chladni, modes n = 5, m = 8, 11 contour levels";
    // The generator's parts (the part a step's next unit belongs to: contours, then done), the raw
    // lines, the compose job's parts, the ink.
    const of = (stage: string) => events.filter((e) => e.startsWith(stage));
    expect(of("generate").at(-1)).toBe("generate 2");
    expect(of("compose").at(-1)).toBe("compose 6");
    expect(events).toEqual([
      ...of("generate"),
      `raw ${r.raw.paths} ${label}`,
      ...of("compose"),
      `ink 420×297 ${label}, seed 1, 2026-12-04`,
    ]);
    expect(r.caption).toBe(`${label}, seed 1, 2026-12-04`);
    expect(r.raw.paths).toBeGreaterThan(100);
    // The caption's strokes are in the composed picture, in its box.
    expect(r.composed.paths).toBeGreaterThan(r.raw.paths);
    expect(decodePaths(r.bin).some((p) => p.points[1] > A3.picture.y1)).toBe(true);
    expect(r.budget.lifts).toBe(r.composed.paths);
    expect(r.budget.cells_over).toBe(0);
    expect(Object.keys(r.ms.stages)).toEqual([...STAGES]);
    expect(stages).toEqual([...STAGES]);
    for (const ms of Object.values(r.ms.stages)) expect(ms).toBeGreaterThanOrEqual(0);
    const sum = (n: number) => Object.values(r.ms.stages).slice(0, n).reduce((a, b) => a + b, 0);
    // The stages add up to the two times, give or take the call's first moments.
    expect(r.ms.firstPreview).toBeGreaterThanOrEqual(sum(3));
    expect(r.ms.firstPreview - sum(3)).toBeLessThan(5);
    expect(r.ms.fullPicture - sum(STAGES.length)).toBeLessThan(5);
    expect(r.ms.fullPicture).toBeGreaterThan(r.ms.firstPreview);
  });

  it("cancels the job it is in, and leaves no job behind", async () => {
    const seen = watchJobs();
    const controller = new AbortController();
    let raw = false;
    const run = drawPicture(client, {
      ...dense,
      signal: controller.signal,
      onProgress: (stage) => stage === "compose" && controller.abort(),
      onRaw: () => (raw = true),
      onInk: () => expect.unreachable("cancelled before the ink"),
    });
    await expect(run).rejects.toMatchObject({ name: "AbortError" });
    expect(raw).toBe(true);
    // The generator job ran to its end; the compose job was sent its cancel, and the worker dropped it.
    expect(seen).toEqual({ started: 2, cancelled: 1 });
    expect(await liveJobs()).toBe(0);
    // The worker carries on: the next picture draws.
    const r = await drawPicture(client, { family: "chladni", source: { from: "defaults" }, date: "2026-12-04", pxPerMm: 1 });
    expect(r.info.values).toEqual({ n: 3, m: 7, levels: 7 });
    expect(r.caption).toBe("Chladni, modes n = 3, m = 7, 15 contour levels, 2026-12-04");
  });

  it("cancels the generator job too", async () => {
    const seen = watchJobs();
    const controller = new AbortController();
    const onRaw = vi.fn();
    const run = drawPicture(client, { ...dense, signal: controller.signal, onProgress: () => controller.abort(), onRaw });
    await expect(run).rejects.toMatchObject({ name: "AbortError" });
    expect(onRaw).not.toHaveBeenCalled();
    expect(seen).toEqual({ started: 1, cancelled: 1 });
    expect(await liveJobs()).toBe(0);
  });

  it("stops when a job's result crosses the cancel on its way back", async () => {
    // The abort comes as the generator job's result arrives, too late for the worker to cancel it.
    const controller = new AbortController();
    const job = client.job.bind(client);
    vi.spyOn(client, "job").mockImplementation((...args: Parameters<EngineClient["job"]>): RunningJob => {
      const running = job(...args);
      return { result: running.result.then((r) => (controller.abort(), r)), cancel: running.cancel };
    });
    const onRaw = vi.fn();
    await expect(drawPicture(client, { ...dense, signal: controller.signal, onRaw })).rejects.toMatchObject({ name: "AbortError" });
    expect(onRaw).not.toHaveBeenCalled();
  });

  // An abort as a stage begins: the stages that aren't jobs stop the draw when they end, and no job
  // starts after it. "draw ink" isn't here: the ink is ready by then, and drawn.
  const stops: [Stage, number][] = [
    ["parameters", 0],
    ["generate", 0],
    ["draw lines", 1],
    ["caption", 1],
    ["compose", 1],
    ["budget", 2],
    ["ink preview", 2],
  ];
  for (const [at, started] of stops) {
    it(`stops when aborted as "${at}" begins, after ${started} jobs`, async () => {
      const seen = watchJobs();
      const controller = new AbortController();
      const onInk = vi.fn();
      const run = drawPicture(client, { ...dense, signal: controller.signal, onStage: (s) => s === at && controller.abort(), onInk });
      await expect(run).rejects.toMatchObject({ name: "AbortError" });
      expect(onInk).not.toHaveBeenCalled();
      expect(seen).toEqual({ started, cancelled: 0 });
      expect(await liveJobs()).toBe(0);
    });
  }

  it("passes a refusal on before any job starts", async () => {
    const onRaw = vi.fn();
    const run = drawPicture(client, {
      family: "chladni",
      source: { from: "values", values: [2, 2, 3] },
      date: "2026-12-04",
      pxPerMm: 1,
      onRaw,
    });
    await expect(run).rejects.toThrow(/n = m = 2/);
    expect(onRaw).not.toHaveBeenCalled();
  });
});

describe("the progress bar", () => {
  it("goes from 0 to the last stage and never back, through both jobs", async () => {
    const seen: number[] = [];
    await drawPicture(client, {
      ...dense,
      onStage: (stage) => seen.push(drawProgress(stage)),
      onProgress: (stage, p) => seen.push(drawProgress(stage, p.done / p.total)),
    });
    expect(seen[0]).toBe(0);
    expect(seen.at(-1)).toBe((STAGES.length - 1) / STAGES.length);
    for (let i = 1; i < seen.length; i++) expect(seen[i], `step ${i}: ${seen.slice(i - 1, i + 1)}`).toBeGreaterThanOrEqual(seen[i - 1]);
    // The jobs move it within their own stage.
    expect(seen.filter((v) => v > 1 / 8 && v < 2 / 8).length).toBeGreaterThan(0);
    expect(seen.filter((v) => v > 4 / 8 && v < 5 / 8).length).toBeGreaterThan(0);
  });

  it("holds a job's fraction to its stage", () => {
    expect(drawProgress("parameters")).toBe(0);
    expect(drawProgress("compose", 0.5)).toBe(4.5 / 8);
    expect(drawProgress("compose", 2)).toBe(5 / 8);
    expect(drawProgress("compose", -1)).toBe(4 / 8);
    expect(drawProgress("generate", NaN)).toBe(1 / 8);
    expect(drawProgress("draw ink", 1)).toBe(1);
  });
});

describe("the pieces", () => {
  it("writes the caption with the seed only when vary drew the parameters", () => {
    const info = { label: "Chladni, modes n = 3, m = 7, 15 contour levels", seed: null } as GeneratorInfo;
    expect(captionText(info, "2026-12-04")).toBe("Chladni, modes n = 3, m = 7, 15 contour levels, 2026-12-04");
    expect(captionText({ ...info, seed: 0 }, "2026-12-04")).toBe("Chladni, modes n = 3, m = 7, 15 contour levels, seed 0, 2026-12-04");
    expect(localDate(new Date(2026, 0, 5, 23, 59))).toBe("2026-01-05");
  });

  it("reads a seed box: a whole number from 0 to 2^32 − 1, or none", () => {
    expect(readSeed("0")).toBe(0);
    expect(readSeed(" 42 ")).toBe(42);
    expect(readSeed(String(MAX_SEED))).toBe(4_294_967_295);
    expect(readSeed("1e3")).toBe(1_000);
    for (const text of ["", "  ", "1.5", "-1", "4294967296", "abc", "NaN", "Infinity"]) expect(readSeed(text), text).toBeUndefined();
  });

  it("picks the ink preview's pixels per mm from the canvas on screen, within the engine's range", () => {
    // A phone: 358 CSS px at 3 device px each, 1,074 px for 420 mm.
    expect(inkPxPerMm(358, 3)).toBe(3);
    expect(inkPxPerMm(640, 2)).toBe(MAX_INK_PX_PER_MM);
    expect(inkPxPerMm(300, 1)).toBe(1);
    expect(inkPxPerMm(0, 2)).toBe(1);
    expect(inkPxPerMm(NaN, 2)).toBe(1);
    expect(inkPxPerMm(5_000, 3)).toBe(4);
  });
});
