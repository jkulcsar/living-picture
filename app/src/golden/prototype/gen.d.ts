// Types for gen.js, retraject's generator prototype, copied verbatim beside
// this file as the reference the S1 gate compares the engine's generators
// with (FROM_RETRAJECT.md). Only what the tests use is declared; gen.js
// itself is plain JavaScript, never type-checked or bundled into the app.

/** A point in millimetres, y down. */
export type Point = [number, number];
export type Polyline = Point[];

/** The prototype's sheet, in mm: 460 × 330 with an 8 mm margin. */
export const FRAME: { W: number; H: number; M: number };

/** The sheet less its margin: 8 to 452 by 8 to 322 mm. */
export function innerBox(): { x0: number; y0: number; x1: number; y1: number };

export function rng(seed: number): () => number;

export interface PrototypeGenerator<P> {
  /** The raw polylines, before the prototype's composer. */
  run(params: P): Polyline[];
  defaults: P;
  vary(seed: number): P;
  label(params: P): string;
}

export interface ChladniParams {
  n: number;
  m: number;
  levels: number;
}

export const GENERATORS: {
  chladni: PrototypeGenerator<ChladniParams>;
};
