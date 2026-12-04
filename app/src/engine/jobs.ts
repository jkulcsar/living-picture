// Running a resumable job (PLAN.md §3): in steps sized to about 40 ms,
// yielding to the event loop between them so a cancel can arrive.
// Cancelling drops the job.

import type { Engine, Step } from "./engine.ts";

export interface StepReport extends Step {
  /** Units asked for. */
  n: number;
  /** How long the step took. */
  ms: number;
}

export interface RunOptions {
  /** Aborting it cancels the job: it is dropped and the run rejects with the signal's reason. */
  signal?: AbortSignal;
  /** Units per step. Without it, steps are sized to about `targetMs`. */
  step?: number;
  /** Default 40 ms. */
  targetMs?: number;
  /** The first step's units when sizing; default 1,000. */
  firstStep?: number;
  onStep?(step: StepReport): void;
}

/** Runs a job to its end and returns its result. */
export async function runJob(engine: Engine, kind: number, params?: Uint8Array, options: RunOptions = {}): Promise<Uint8Array> {
  const { signal, targetMs = 40 } = options;
  signal?.throwIfAborted();
  const handle = engine.jobStart(kind, params);
  const firstStep = options.firstStep ?? 1_000;
  let n = options.step ?? firstStep;
  try {
    let part = engine.jobStep(handle, 0).part;
    for (;;) {
      const t0 = performance.now();
      const step = engine.jobStep(handle, n);
      const ms = performance.now() - t0;
      options.onStep?.({ ...step, n, ms });
      if (step.finished) return engine.jobFinish(handle);
      await yieldToEventLoop();
      signal?.throwIfAborted();
      if (options.step === undefined) {
        // A new part of the job, whose units may cost far more (Job::step):
        // size afresh from the first step.
        n = step.part !== part ? firstStep : nextStep(n, ms, targetMs);
      }
      part = step.part;
    }
  } catch (e) {
    // Cancelled or failed: nothing may stay behind (a no-op if finish took it).
    if (!engine.dead) engine.jobDrop(handle);
    throw e;
  }
}

/** The next step's units: scaled towards the target time, by at most 4× either way. */
export function nextStep(n: number, ms: number, targetMs: number): number {
  const scale = ms > 0 ? Math.min(4, Math.max(0.25, targetMs / ms)) : 4;
  return Math.min(2 ** 31, Math.max(1, Math.round(n * scale)));
}

/** A yield goes through a timer when the last one that did is this long ago or more (see yieldToEventLoop). */
export const TIMER_TURN_MS = 50;
let lastTimerTurn = -Infinity;

/**
 * Lets the event loop run: messages (a cancel), timers.
 *
 * Mostly through a MessageChannel message: a task with no minimum delay,
 * unlike a chain of setTimeout(0), which browsers clamp to 4 ms (3.9 ms a
 * yield, measured in WebKit). But WebKit runs message tasks before timers:
 * with only channel yields, a timer set in the worker never fired during a
 * long job (Safari 27.2 on the iPhone, WebKit 27.2 on the Mac, 2026-12-04).
 * So the first yield 50 ms or more after the last timer yield is a
 * setTimeout(0) instead, which lets timers that are due run first: with
 * 40 ms steps that is every second yield, and a timer waits up to two
 * steps. Scheduled from a message task it isn't clamped; when steps take
 * 50 ms or more, every yield is a timer and the 4 ms clamp returns.
 */
export function yieldToEventLoop(): Promise<void> {
  const t = performance.now();
  if (t - lastTimerTurn >= TIMER_TURN_MS) {
    lastTimerTurn = t;
    return new Promise((resolve) => setTimeout(resolve, 0));
  }
  return new Promise((resolve) => {
    const { port1, port2 } = new MessageChannel();
    port1.onmessage = () => {
      port1.close();
      resolve();
    };
    port2.postMessage(null);
  });
}
