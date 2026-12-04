// Messages between the app and its engine worker (app/src/worker.ts).

import type { Versions } from "./engine.ts";
import type { Check, GoldenReport } from "../golden/golden.ts";

export type Request =
  | { id: number; type: "version" }
  /** The golden test, inside the worker. */
  | { id: number; type: "golden" }
  /** A resumable job, run in steps of about 40 ms. */
  | { id: number; type: "job"; kind: number; params?: Uint8Array }
  /** Cancels request `id`. */
  | { id: number; type: "cancel" };

export interface JobProgress {
  done: number;
  total: number;
  /** Units in the last step, and how long it took. */
  n: number;
  ms: number;
}

export type Reply =
  | { id: number; type: "version"; value: Versions }
  | { id: number; type: "golden"; value: GoldenReport }
  | { id: number; type: "job"; value: Uint8Array }
  | { id: number; type: "check"; check: Check }
  | { id: number; type: "progress"; progress: JobProgress }
  | { id: number; type: "cancelled" }
  | { id: number; type: "error"; message: string };
