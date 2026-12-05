// Messages between the app and its engine worker (app/src/worker.ts).

import type { Budget, Family, GeneratorInfo, GeneratorSource, InkPreview, Versions } from "./engine.ts";
import type { Check, GoldenReport } from "../golden/golden.ts";

export type Request =
  | { id: number; type: "version" }
  /** The golden test, inside the worker. */
  | { id: number; type: "golden" }
  /** A resumable job, run in steps of about 40 ms. */
  | { id: number; type: "job"; kind: number; params?: Uint8Array }
  /** A family and one generator of it (lp_generator). */
  | { id: number; type: "generator"; family: Family; source: GeneratorSource }
  /** A caption's strokes (lp_caption). */
  | { id: number; type: "caption"; text: string }
  /** A composed picture's budget and ledger (lp_budget). */
  | { id: number; type: "budget"; paths: Uint8Array }
  /** A picture's ink preview over the sheet (lp_ink). */
  | { id: number; type: "ink"; paths: Uint8Array; pxPerMm: number }
  /** Cancels request `id`. */
  | { id: number; type: "cancel" };

export interface JobProgress {
  done: number;
  total: number;
  /** The part the next unit belongs to, as the engine numbers them, and its name (jobPartName). */
  part: number;
  name: string;
  /** Units in the last step, and how long it took. */
  n: number;
  ms: number;
}

export type Reply =
  | { id: number; type: "version"; value: Versions }
  | { id: number; type: "golden"; value: GoldenReport }
  | { id: number; type: "job"; value: Uint8Array }
  | { id: number; type: "generator"; value: GeneratorInfo }
  | { id: number; type: "caption"; value: Uint8Array }
  | { id: number; type: "budget"; value: Budget }
  | { id: number; type: "ink"; value: InkPreview }
  | { id: number; type: "check"; check: Check }
  | { id: number; type: "progress"; progress: JobProgress }
  | { id: number; type: "cancelled" }
  | { id: number; type: "error"; message: string };
