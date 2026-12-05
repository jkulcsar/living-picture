// A generator's picture from its parameters to the screen (S1 item 4): in
// the engine's worker, the generator job; then at once its raw lines, the
// first preview; then the caption, the compose job, the budget and the ink
// preview, which takes the raw lines' place. Every stage is timed, and the
// two times the S1 gate records, to the first preview and to the full
// picture, run from the click.

import type { EngineClient } from "./engine/client.ts";
import {
  A3,
  JOB_COMPOSE,
  JOB_GENERATOR,
  composeParams,
  generatorJobParams,
  type Budget,
  type Family,
  type GeneratorInfo,
  type GeneratorSource,
  type InkPreview,
} from "./engine/engine.ts";
import type { JobProgress } from "./engine/protocol.ts";
import { decodePaths, type Path } from "./engine/paths.ts";

/** The finest ink preview the engine makes (engine-wasm's MAX_INK_PX_PER_MM). */
export const MAX_INK_PX_PER_MM = 4;

/** The stages, in order, as the timings name them. */
export const STAGES = ["parameters", "generate", "draw lines", "caption", "compose", "budget", "ink preview", "draw ink"] as const;
export type Stage = (typeof STAGES)[number];

/**
 * How far a draw is, from 0 to 1, for a progress bar: an eighth for each stage done, and the part of
 * this one's eighth its job has done (`fraction`, done / total, for the two jobs). It never goes back.
 */
export function drawProgress(stage: Stage, fraction = 0): number {
  const part = Number.isFinite(fraction) ? Math.min(1, Math.max(0, fraction)) : 0;
  return (STAGES.indexOf(stage) + part) / STAGES.length;
}

/** The largest seed: a family's `vary` takes a u32. */
export const MAX_SEED = 2 ** 32 - 1;
/** What a seed is, as the page says when a seed box holds something else. */
export const SEED_RULE = `A seed is a whole number from 0 to ${MAX_SEED}`;

/** The seed a box holds, or undefined if it holds none: empty, a fraction, or out of range. */
export function readSeed(text: string): number | undefined {
  const seed = text.trim() === "" ? NaN : Number(text);
  return Number.isInteger(seed) && seed >= 0 && seed <= MAX_SEED ? seed : undefined;
}

export interface DrawRequest {
  family: Family;
  source: GeneratorSource;
  /** The caption's date, YYYY-MM-DD. */
  date: string;
  /** The ink preview's pixels per mm, 1 to MAX_INK_PX_PER_MM. */
  pxPerMm: number;
  /** When it was asked for (performance.now()): the times run from it. Default: the call. */
  t0?: number;
  /** Aborting it cancels a running job; the draw then rejects with an AbortError. */
  signal?: AbortSignal;
  /** As each stage begins. */
  onStage?(stage: Stage): void;
  /** A job's progress: the generator job's, then the compose job's. */
  onProgress?(stage: "generate" | "compose", progress: JobProgress): void;
  /** The raw lines, at once: the first preview. Its time counts in the first preview's. */
  onRaw?(paths: Path[], info: GeneratorInfo): void;
  /** The ink preview, for the screen. Its time counts in the full picture's. */
  onInk?(ink: InkPreview, caption: string): void;
}

export interface Counts {
  paths: number;
  points: number;
}

export interface DrawResult {
  info: GeneratorInfo;
  /** The caption's text. */
  caption: string;
  raw: Counts;
  composed: Counts;
  /** The composed picture, in drawing order. */
  bin: Uint8Array;
  budget: Budget;
  pxPerMm: number;
  ms: {
    /** From t0 to the raw lines drawn. */
    firstPreview: number;
    /** From t0 to the ink preview drawn. */
    fullPicture: number;
    stages: Record<Stage, number>;
  };
}

/** A date as the caption gives it: YYYY-MM-DD, in local time. */
export function localDate(d = new Date()): string {
  const two = (n: number) => String(n).padStart(2, "0");
  return `${d.getFullYear()}-${two(d.getMonth() + 1)}-${two(d.getDate())}`;
}

/**
 * The caption: the family's label, the seed if `vary` drew the parameters, and the date. The page
 * gives the day the picture is made: whether a caption shows the day made or the day drawn is
 * PLAN.md §14, question 3 (for the day drawn, the Pi would set the caption when the drawing starts).
 */
export function captionText(info: GeneratorInfo, date: string): string {
  return info.seed === null ? `${info.label}, ${date}` : `${info.label}, seed ${info.seed}, ${date}`;
}

/** The ink preview's pixels per mm for a canvas this wide on screen: as sharp as the screen, within the engine's range. */
export function inkPxPerMm(cssWidth: number, devicePixelRatio: number): number {
  const sheetMm = (A3.area.x1 - A3.area.x0) / 1000;
  const px = Math.ceil((cssWidth * devicePixelRatio) / sheetMm);
  return Math.min(MAX_INK_PX_PER_MM, Math.max(1, Number.isFinite(px) ? px : 1));
}

const count = (paths: Path[]): Counts => ({ paths: paths.length, points: paths.reduce((n, p) => n + p.points.length / 2, 0) });

/** Draws a generator's picture, stage by stage, in the engine's worker. */
export async function drawPicture(client: EngineClient, request: DrawRequest): Promise<DrawResult> {
  const { signal } = request;
  const t0 = request.t0 ?? performance.now();
  const stages = {} as Record<Stage, number>;
  let last = performance.now();
  /** Ends a stage, and begins the next, if any: returns the time from t0. */
  const lap = (stage: Stage) => {
    const now = performance.now();
    stages[stage] = now - last;
    last = now;
    const next = STAGES[STAGES.indexOf(stage) + 1];
    if (next) request.onStage?.(next);
    return now - t0;
  };
  const job = async (stage: "generate" | "compose", kind: number, params: Uint8Array) => {
    signal?.throwIfAborted();
    const running = client.job(kind, params, (p) => request.onProgress?.(stage, p));
    const cancel = () => running.cancel();
    signal?.addEventListener("abort", cancel);
    try {
      const result = await running.result;
      // A result that crossed the cancel on its way back: the draw stops all the same.
      signal?.throwIfAborted();
      return result;
    } finally {
      signal?.removeEventListener("abort", cancel);
    }
  };
  const step = async <T>(call: Promise<T>): Promise<T> => {
    const value = await call;
    signal?.throwIfAborted();
    return value;
  };

  // Checks the parameters and gives the label, before the job starts.
  request.onStage?.("parameters");
  const info = await step(client.generator(request.family, request.source));
  lap("parameters");
  const raw = await job("generate", JOB_GENERATOR, generatorJobParams(A3.picture, request.family, request.source));
  lap("generate");
  const rawPaths = decodePaths(raw);
  request.onRaw?.(rawPaths, info);
  const firstPreview = lap("draw lines");

  const caption = captionText(info, request.date);
  const captionBin = await step(client.caption(caption));
  lap("caption");
  const bin = await job("compose", JOB_COMPOSE, composeParams(raw, captionBin));
  lap("compose");
  const budget = await step(client.budget(bin));
  lap("budget");
  const ink = await step(client.ink(bin, request.pxPerMm));
  lap("ink preview");
  request.onInk?.(ink, caption);
  const fullPicture = lap("draw ink");

  return {
    info,
    caption,
    raw: count(rawPaths),
    composed: count(decodePaths(bin)),
    bin,
    budget,
    pxPerMm: request.pxPerMm,
    ms: { firstPreview, fullPicture, stages },
  };
}
