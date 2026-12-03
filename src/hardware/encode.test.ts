import { describe, expect, it } from "vitest";
import { evaluatePath, planPath } from "../planner/path";
import { LAWS } from "../trajectory";
import {
  encodePlannedPath,
  encodeSampled,
  mergeAxisPulses,
  stepsPerRadian,
  type AxisMap,
  type EncodedRun,
} from "./encode";
import { MAX_DT_US } from "./protocol";

/**
 * The encoder's contract is the bench gate in miniature: every step the
 * plan asks for reaches the record stream exactly once, in time order, no
 * closer than the bridge allows, and a path that comes home brings every
 * motor home to the step.
 */

const LIMITS = { maxVelocity: 1.5, maxAcceleration: 3 };
const SPR = stepsPerRadian(200, 16); // 1/16 microsteps, motor = joint
const AXES: AxisMap[] = [0, 1, 2].map((joint) => ({ joint, stepsPerUnit: SPR }));

const tour = () =>
  planPath({
    waypoints: [
      [0, 0, 0],
      [1.2345, -0.5, 0.3],
      [-0.4321, 0.25, 0.9876],
      [0, 0, 0],
    ],
    laws: [LAWS.quintic, LAWS.trapezoidal, LAWS.cubic],
    limits: [LIMITS, LIMITS, LIMITS],
  });

/** Replay the records like the bridge counts them. */
function replay(run: EncodedRun, axes: number) {
  const pulses = new Array(axes).fill(0);
  const net = new Array(axes).fill(0);
  const stepTimes: number[][] = Array.from({ length: axes }, () => []);
  let t = 0;
  for (const [dt, step, dir] of run.records) {
    t += dt;
    for (let k = 0; k < axes; k++) {
      if (step & (1 << k)) {
        pulses[k]++;
        net[k] += dir & (1 << k) ? 1 : -1;
        stepTimes[k].push(t);
      }
    }
  }
  return { pulses, net, stepTimes, end: t };
}

function expectWellFormed(run: EncodedRun, minDt = 30) {
  for (const [dt, step, dir] of run.records) {
    expect(dt).toBeGreaterThanOrEqual(minDt);
    expect(dt).toBeLessThanOrEqual(MAX_DT_US);
    expect(step & ~0b111).toBe(0);
    expect(dir & ~step).toBe(0); // direction bits only where a motor steps
  }
}

describe("encodePlannedPath", () => {
  it("brings every motor home on a closed path, and DONE's counts match the records", () => {
    const run = encodePlannedPath(tour(), AXES);
    expectWellFormed(run);
    const r = replay(run, 3);
    expect(r.pulses).toEqual(run.pulses);
    expect(r.net).toEqual(run.net);
    expect(run.net).toEqual([0, 0, 0]);
    expect(run.saturated).toEqual([false, false, false]);
    expect(r.end).toBe(run.durationUs);
  });

  it("delivers exactly the steps between the rounded waypoints", () => {
    const path = tour();
    const run = encodePlannedPath(path, AXES);
    const grid = (p: number) => Math.round(p * SPR);
    const wps = [
      [0, 0, 0],
      [1.2345, -0.5, 0.3],
      [-0.4321, 0.25, 0.9876],
      [0, 0, 0],
    ];
    for (let k = 0; k < 3; k++) {
      let expected = 0;
      for (let w = 1; w < wps.length; w++) expected += Math.abs(grid(wps[w][k]) - grid(wps[w - 1][k]));
      expect(run.pulses[k]).toBe(expected);
    }
  });

  it("keeps one motor's steps apart and close to the planned curve", () => {
    const path = tour();
    const run = encodePlannedPath(path, AXES);
    const r = replay(run, 3);
    for (let k = 0; k < 3; k++) {
      const times = r.stepTimes[k];
      for (let i = 1; i < times.length; i++) expect(times[i] - times[i - 1]).toBeGreaterThanOrEqual(30);
    }
    // Staircase vs the ideal position, sampled through the run.
    let i = 0;
    let t = 0;
    const pos = [0, 0, 0];
    for (let sample = 1; sample < 200; sample++) {
      const tUs = (sample / 200) * path.duration * 1e6;
      while (i < run.records.length && t + run.records[i][0] <= tUs + 30) {
        t += run.records[i][0];
        const [, step, dir] = run.records[i];
        for (let k = 0; k < 3; k++) if (step & (1 << k)) pos[k] += dir & (1 << k) ? 1 : -1;
        i++;
      }
      const ideal = evaluatePath(path, tUs / 1e6);
      for (let k = 0; k < 3; k++) {
        expect(Math.abs(pos[k] - ideal[k].position * SPR)).toBeLessThan(3);
      }
    }
  });

  it("uses an absolute step grid, so per-segment rounding cannot drift", () => {
    // Each leg is 0.4 or 0.8 of a step: rounding each leg alone would
    // give 0 + 0 − 1 and leave the motor one step off home.
    const path = planPath({
      waypoints: [[0], [0.4], [0.8], [0]],
      laws: [LAWS.quintic, LAWS.quintic, LAWS.quintic],
      limits: [LIMITS],
    });
    const run = encodePlannedPath(path, [{ joint: 0, stepsPerUnit: 1 }]);
    expect(run.net).toEqual([0]);
    expect(run.pulses).toEqual([2]); // 0 → 0 → 1 → 0 on the grid
  });

  it("flips the direction bits of an inverted motor", () => {
    const path = tour();
    const plain = encodePlannedPath(path, AXES);
    const inverted = encodePlannedPath(path, [AXES[0], { ...AXES[1], invert: true }, AXES[2]]);
    expect(inverted.pulses).toEqual(plain.pulses);
    const a = replay(plain, 3).stepTimes[1].length;
    expect(a).toBe(plain.pulses[1]);
    // Same step times, opposite direction bits on axis 1 only.
    const bits = (run: EncodedRun, k: number) =>
      run.records.filter(([, s]) => s & (1 << k)).map(([, , d]) => (d >> k) & 1);
    expect(bits(inverted, 1)).toEqual(bits(plain, 1).map((b) => 1 - b));
    expect(bits(inverted, 0)).toEqual(bits(plain, 0));
  });

  it("bridges long pauses with step-free keep-alive records", () => {
    // Joint 1 sits still while joint 0 travels far and slowly: motor 1's
    // gap between its two legs is several seconds.
    const path = planPath({
      waypoints: [
        [0, 0],
        [0, 0.01],
        [3, 0.01],
        [3, 0],
      ],
      laws: [LAWS.quintic, LAWS.quintic, LAWS.quintic],
      limits: [LIMITS, LIMITS],
    });
    const run = encodePlannedPath(path, [{ joint: 1, stepsPerUnit: SPR }]);
    expectWellFormed(run);
    expect(run.records.some(([dt, step]) => step === 0 && dt > 0)).toBe(true);
    const r = replay(run, 1);
    expect(r.net).toEqual([0]);
    expect(r.end).toBe(run.durationUs);
  });

  it("refuses a motor mapped to a joint the plan does not have", () => {
    expect(() => encodePlannedPath(tour(), [{ joint: 5, stepsPerUnit: SPR }])).toThrow(RangeError);
    expect(() => encodePlannedPath(tour(), [{ joint: 0, stepsPerUnit: 0 }])).toThrow(RangeError);
  });

  it("reports saturation when the grid is too coarse for the speed, and still ends on target", () => {
    const run = encodePlannedPath(tour(), AXES, { quantumHz: 300, minDtUs: 30 });
    expect(run.saturated.some(Boolean)).toBe(true);
    expect(run.net).toEqual([0, 0, 0]);
    expectWellFormed(run);
  });
});

describe("encodeSampled", () => {
  it("agrees with the segment encoder on step counts for rest-to-rest motion", () => {
    const path = tour();
    const seg = encodePlannedPath(path, AXES);
    const sampled = encodeSampled(path.duration, (t) => evaluatePath(path, t), AXES);
    expectWellFormed(sampled);
    expect(sampled.pulses).toEqual(seg.pulses);
    expect(sampled.net).toEqual([0, 0, 0]);
    expect(sampled.saturated).toEqual([false, false, false]);
  });
});

describe("mergeAxisPulses", () => {
  it("shares a record between motors stepping within the minimum spacing", () => {
    const run = mergeAxisPulses(
      [[{ t: 0.001, direction: 1 }], [{ t: 0.00101, direction: -1 }]],
      [
        { joint: 0, stepsPerUnit: 1 },
        { joint: 1, stepsPerUnit: 1 },
      ],
      30,
    );
    expect(run.records).toEqual([[1030, 0b11, 0b01]]);
    expect(run.merged).toBe(1);
  });

  it("moves one motor's clashing step later instead", () => {
    const run = mergeAxisPulses(
      [
        [
          { t: 0.001, direction: 1 },
          { t: 0.00101, direction: 1 },
        ],
      ],
      [{ joint: 0, stepsPerUnit: 1 }],
      30,
    );
    expect(run.records).toEqual([
      [1030, 1, 1],
      [30, 1, 1],
    ]);
    expect(run.shifted).toBe(1);
  });

  it("measures the peak record rate", () => {
    const steady = Array.from({ length: 3000 }, (_, i) => ({ t: i / 1000, direction: 1 as const }));
    const run = mergeAxisPulses([steady], [{ joint: 0, stepsPerUnit: 1 }], 30);
    expect(run.peakRecordRate).toBe(1000);
  });
});

describe("stepsPerRadian", () => {
  it("is motor steps per turn over 2π, scaled by the ratio", () => {
    expect(stepsPerRadian(200, 16)).toBeCloseTo(3200 / (2 * Math.PI), 12);
    expect(stepsPerRadian(200, 16, 4)).toBeCloseTo((4 * 3200) / (2 * Math.PI), 12);
  });
});
