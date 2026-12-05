// Running resumable jobs: the result doesn't depend on the step size, and a
// cancel stops the job within a step or two and drops it.

import { readFileSync } from "node:fs";
import { beforeAll, describe, expect, it } from "vitest";
import { EngineHost, JOB_GOLDEN, type Engine } from "./engine.ts";
import { nextStep, runJob, type StepReport } from "./jobs.ts";

const decoder = new TextDecoder();
const sizes = (m: number, s: number) => new Uint8Array(new Uint32Array([m, s]).buffer);

let engine: Engine;

beforeAll(async () => {
  const host = await EngineHost.fromBytes(readFileSync(new URL("./engine.wasm", import.meta.url)));
  engine = await host.engine();
});

describe("runJob", () => {
  it("gives the same result at any step size", async () => {
    const params = sizes(1_001, 1_237);
    const once = decoder.decode(engine.jobFinish(engine.jobStart(JOB_GOLDEN, params)));
    for (const step of [1, 7, 121, 1_000, 65_521, undefined]) {
      const steps: StepReport[] = [];
      const out = await runJob(engine, JOB_GOLDEN, params, { step, firstStep: 10, onStep: (s) => steps.push(s) });
      expect(decoder.decode(out), `step ${step}`).toBe(once);
      // Progress only moves forward, by at most a step, and ends complete.
      let done = 0;
      for (const s of steps) {
        expect(s.done).toBeGreaterThan(done);
        expect(s.done - done).toBeLessThanOrEqual(s.n);
        done = s.done;
      }
      expect(steps.at(-1)).toMatchObject({ done: 8 * 1_001 + 7 * 1_237, finished: true });
    }
    expect(engine.jobs()).toBe(0);
  });

  it("cancels between steps and drops the job", async () => {
    const controller = new AbortController();
    let steps = 0;
    const run = runJob(engine, JOB_GOLDEN, sizes(50_000_000, 50_000_000), {
      signal: controller.signal,
      step: 10_000,
      onStep: () => {
        if (++steps === 3) controller.abort();
      },
    });
    await expect(run).rejects.toMatchObject({ name: "AbortError" });
    expect(steps).toBe(3);
    expect(engine.jobs()).toBe(0);
  });

  it("cancels from a timer, as a message would, within a step or two", async () => {
    const controller = new AbortController();
    // From when the timer is due: its callback runs only between steps.
    const due = performance.now() + 100;
    setTimeout(() => controller.abort(), 100);
    const run = runJob(engine, JOB_GOLDEN, sizes(50_000_000, 50_000_000), { signal: controller.signal });
    await expect(run).rejects.toMatchObject({ name: "AbortError" });
    expect(performance.now() - due).toBeLessThan(250);
    expect(engine.jobs()).toBe(0);
  });

  it("sizes afresh where a new part of the job begins", async () => {
    // The golden job's steps end where a part begins (mulberry32, then each
    // function), and a unit's cost changes there.
    const steps: StepReport[] = [];
    await runJob(engine, JOB_GOLDEN, sizes(1_001, 1_237), { firstStep: 10, onStep: (s) => steps.push(s) });
    const ends = [8 * 1_001];
    for (let f = 1; f <= 7; f++) ends.push(8 * 1_001 + f * 1_237);
    expect(steps.filter((s) => ends.includes(s.done)).map((s) => s.done)).toEqual(ends);
    for (let i = 1; i < steps.length - 1; i++) {
      if (steps[i].part !== steps[i - 1].part) expect(steps[i + 1].n, `after step ${i}`).toBe(10);
    }
  });

  it("sizes afresh after a step that ends exactly where a part begins", async () => {
    // 125 × 8 = 1,000 units of mulberry32: the first step of 1,000 isn't short.
    const steps: StepReport[] = [];
    await runJob(engine, JOB_GOLDEN, sizes(125, 20_000), { onStep: (s) => steps.push(s) });
    expect(steps[0]).toMatchObject({ n: 1_000, done: 1_000, part: 1 });
    expect(steps[1].n).toBe(1_000);
  });

  it("doesn't start when already cancelled", async () => {
    const controller = new AbortController();
    controller.abort();
    await expect(runJob(engine, JOB_GOLDEN, undefined, { signal: controller.signal })).rejects.toMatchObject({
      name: "AbortError",
    });
    expect(engine.jobs()).toBe(0);
  });

  it("passes a refusal on and leaves no job", async () => {
    await expect(runJob(engine, JOB_GOLDEN, new Uint8Array(4))).rejects.toThrow(/0, 8, 12 or 16 bytes/);
    expect(engine.jobs()).toBe(0);
  });
});

describe("nextStep", () => {
  it("scales towards the target, by at most 4× either way", () => {
    expect(nextStep(1000, 20, 40)).toBe(2000);
    expect(nextStep(1000, 80, 40)).toBe(500);
    expect(nextStep(1000, 1, 40)).toBe(4000);
    expect(nextStep(1000, 1000, 40)).toBe(250);
    expect(nextStep(1000, 0, 40)).toBe(4000);
    expect(nextStep(1, 1000, 40)).toBe(1);
    expect(nextStep(2 ** 31, 1, 40)).toBe(2 ** 31);
  });
});
