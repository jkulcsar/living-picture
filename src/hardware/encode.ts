/**
 * The encoder — planned motion in, the bridge's record stream out. The
 * direct descendant of the 1997 `bCommByte`, which packed the step and
 * direction bits of three motors into one byte for LPT1: here each record
 * is (Δt µs, step mask, direction mask), one bit per motor.
 *
 *   PlannedPath ──per joint, per segment──▶ quantizeSegment (per-step)
 *               ──▶ step times per motor ──merge──▶ records
 *
 * Rest-to-rest paths go through the 1997 quantizer itself (src/stepper),
 * so the bench plays exactly the pulse train the stepper explorer draws.
 * Plans that are not segment-based (blended vias, Cartesian line moves)
 * go through `encodeSampled`, which tracks the continuous position on the
 * same time grid.
 *
 * Positions are kept on an absolute step grid: each segment's step count
 * is the difference of its rounded endpoints, measured from the path's
 * start, so a path that returns to its first waypoint returns every motor
 * to exactly the step it started on — the paper-flag test, guaranteed.
 */
import type { PlannedPath } from "../planner/path";
import { quantizeSegment } from "../stepper/tca";
import type { MotionState } from "../trajectory";
import { MAX_DT_US, type BridgeRecord } from "./protocol";

/** One motor: which joint of the plan it follows, and how finely. */
export interface AxisMap {
  joint: number;
  /** Motor steps per joint unit (per radian for the robot's joints). */
  stepsPerUnit: number;
  /** Flip the direction bit, for a motor mounted the other way round. */
  invert?: boolean;
}

export interface EncodeOptions {
  /** The bridge's minimum record spacing, from HELLO. Default 30 µs. */
  minDtUs?: number;
  /** The step-time grid: the 1997 timer-interrupt rate. Default 20 kHz,
   * so one motor's steps are at least 50 µs apart. */
  quantumHz?: number;
  /** Length of one quantizer division, in seconds. Default 5 ms. */
  divisionSeconds?: number;
}

export interface AxisPulse {
  /** Seconds from the start of the plan. */
  t: number;
  direction: 1 | -1;
}

export interface EncodedRun {
  records: BridgeRecord[];
  /** Per bridge axis: the step pulses and signed net steps the bridge's
   * DONE must report. `net` is in wire terms, after `invert`. */
  pulses: number[];
  net: number[];
  /** The record timeline's length, µs: when the last step fires. */
  durationUs: number;
  /** Steps moved up to one minimum spacing earlier, to share a record
   * with another motor's step. */
  merged: number;
  /** Steps moved later to keep the minimum spacing. */
  shifted: number;
  /** Per axis: the motion asked for more steps than the grid could time,
   * so some steps came late (sampled) or were dropped and replaced at the
   * end (segments). Treat as "slow the plan down". */
  saturated: boolean[];
  /** Highest record rate in any 100 ms window, records per second. The
   * Pi 1 builds waves for about 5,000 records/s at most. */
  peakRecordRate: number;
}

/** The record rate a Pi 1 B+ sustained on the bench (2026-12-03): one motor
 * at 6,000 steps/s took 79–92 % of each wave's play time. Plans above this
 * would underrun. */
export const PI1_MAX_RECORD_RATE = 5000;

/** Motor steps per radian of joint motion. `ratio` is motor turns per
 * joint turn (1 = the motor shaft stands in for the joint). */
export function stepsPerRadian(stepsPerRev: number, microsteps: number, ratio = 1): number {
  return (stepsPerRev * microsteps * ratio) / (2 * Math.PI);
}

function checkAxes(axes: readonly AxisMap[], jointCount: number): void {
  if (axes.length === 0 || axes.length > 8) {
    throw new RangeError(`The bridge drives 1 to 8 motors, got ${axes.length}`);
  }
  axes.forEach((a, k) => {
    if (!Number.isInteger(a.joint) || a.joint < 0 || a.joint >= jointCount) {
      throw new RangeError(`Motor ${k} follows joint ${a.joint}, but the plan has ${jointCount} joints`);
    }
    if (!(a.stepsPerUnit > 0)) {
      throw new RangeError(`Motor ${k}: steps per unit must be positive, got ${a.stepsPerUnit}`);
    }
  });
}

/** A rest-to-rest path, through the 1997 per-step quantizer. */
export function encodePlannedPath(
  path: PlannedPath,
  axes: readonly AxisMap[],
  options: EncodeOptions = {},
): EncodedRun {
  checkAxes(axes, path.jointCount);
  const quantumHz = options.quantumHz ?? 20000;
  const divisionSeconds = options.divisionSeconds ?? 0.005;
  const quantum = 1 / quantumHz;
  const saturated = axes.map(() => false);

  const perAxis = axes.map((axis, k) => {
    const spu = axis.stepsPerUnit;
    const origin = path.segments[0][axis.joint].start;
    const grid = (position: number) => Math.round((position - origin) * spu);
    const out: AxisPulse[] = [];
    path.segments.forEach((group, s) => {
      const seg = group[axis.joint];
      const t0 = path.times[s];
      const want = grid(seg.end) - grid(seg.start);
      const local: AxisPulse[] = [];
      if (seg.duration > 0) {
        const totalQuanta = Math.floor(seg.duration * quantumHz);
        const divisions = Math.max(1, Math.min(Math.round(seg.duration / divisionSeconds), totalQuanta));
        if (totalQuanta >= 1) {
          const q = quantizeSegment(seg, { stepsPerUnit: spu, quantumHz, divisions, timing: "per-step" });
          if (q.saturated) saturated[k] = true;
          for (const p of q.pulses) local.push({ t: t0 + p.t, direction: p.direction });
        }
      }
      // Reconcile with the absolute grid: the quantizer rounds each
      // segment's own distance, the grid rounds positions. They differ by
      // at most a step (more only when saturated, which dropped steps).
      let diff = want - local.reduce((n, p) => n + p.direction, 0);
      while (diff !== 0) {
        const dir = Math.sign(diff) as 1 | -1;
        const last = local[local.length - 1];
        if (last && last.direction === -dir) {
          local.pop();
        } else {
          const after = Math.max(t0 + seg.duration, last ? last.t : -Infinity);
          local.push({ t: after + quantum, direction: dir });
          if (Math.abs(diff) > 1) saturated[k] = true;
        }
        diff -= dir;
      }
      out.push(...local);
    });
    return out;
  });
  return mergeAxisPulses(perAxis, axes, options.minDtUs ?? 30, saturated);
}

/** Any plan that can say where its joints are at time t — blended via
 * paths, Cartesian line moves. Tracks each motor's rounded target on the
 * quantum grid, at most one step per motor per tick. */
export function encodeSampled(
  duration: number,
  stateAt: (t: number) => readonly MotionState[],
  axes: readonly AxisMap[],
  options: EncodeOptions = {},
): EncodedRun {
  if (!(duration >= 0) || !Number.isFinite(duration)) {
    throw new RangeError(`Plan duration must be finite and ≥ 0, got ${duration}`);
  }
  const first = stateAt(0);
  checkAxes(axes, first.length);
  const quantumHz = options.quantumHz ?? 20000;
  const quantum = 1 / quantumHz;
  const origin = axes.map((a) => first[a.joint].position);
  const target = (states: readonly MotionState[], k: number) =>
    Math.round((states[axes[k].joint].position - origin[k]) * axes[k].stepsPerUnit);
  const current = axes.map(() => 0);
  const perAxis: AxisPulse[][] = axes.map(() => []);
  const saturated = axes.map(() => false);

  const ticks = Math.ceil(duration * quantumHz);
  for (let i = 1; i <= ticks; i++) {
    const t = Math.min(i * quantum, duration);
    const states = stateAt(t);
    for (let k = 0; k < axes.length; k++) {
      const d = target(states, k) - current[k];
      if (d === 0) continue;
      const dir = Math.sign(d) as 1 | -1;
      perAxis[k].push({ t, direction: dir });
      current[k] += dir;
      if (Math.abs(d) > 1) saturated[k] = true;
    }
  }
  // Steps still owed at the end (only after saturation): pay them out on
  // the grid so the motor finishes where the plan does.
  const last = stateAt(duration);
  for (let k = 0; k < axes.length; k++) {
    let t = duration;
    while (current[k] !== target(last, k)) {
      const dir = Math.sign(target(last, k) - current[k]) as 1 | -1;
      t += quantum;
      perAxis[k].push({ t, direction: dir });
      current[k] += dir;
      saturated[k] = true;
    }
  }
  return mergeAxisPulses(perAxis, axes, options.minDtUs ?? 30, saturated);
}

/**
 * Merge per-motor step times into the bridge's record stream. Steps of
 * different motors closer than `minDtUs` share one record (the later one
 * moves earlier by less than the spacing); a motor's own steps never
 * share a record, so a clash moves the later step later. Gaps longer than
 * a u16 are bridged with step-free keep-alive records.
 */
export function mergeAxisPulses(
  perAxis: readonly (readonly AxisPulse[])[],
  axes: readonly AxisMap[],
  minDtUs: number,
  saturated: boolean[] = axes.map(() => false),
): EncodedRun {
  if (!Number.isInteger(minDtUs) || minDtUs < 1) throw new RangeError(`minDtUs must be ≥ 1, got ${minDtUs}`);
  const events: { tu: number; axis: number; forward: boolean }[] = [];
  const pulses = axes.map(() => 0);
  const net = axes.map(() => 0);
  perAxis.forEach((list, k) => {
    for (const p of list) {
      const forward = (p.direction > 0) !== Boolean(axes[k].invert);
      // The first record must sit at least minDt after the start.
      events.push({ tu: Math.round(p.t * 1e6) + minDtUs, axis: k, forward });
      pulses[k]++;
      net[k] += forward ? 1 : -1;
    }
  });
  events.sort((a, b) => a.tu - b.tu || a.axis - b.axis);

  const records: [number, number, number][] = [];
  const times: number[] = [];
  let prev = 0;
  let merged = 0;
  let shifted = 0;
  for (const e of events) {
    const bit = 1 << e.axis;
    let tu = e.tu;
    const last = records[records.length - 1];
    if (last && tu - prev < minDtUs) {
      if ((last[1] & bit) === 0) {
        last[1] |= bit;
        if (e.forward) last[2] |= bit;
        merged++;
        continue;
      }
      tu = prev + minDtUs;
      shifted++;
    }
    let gap = tu - prev;
    while (gap > MAX_DT_US) {
      const piece = gap - MAX_DT_US >= minDtUs ? MAX_DT_US : gap - minDtUs;
      records.push([piece, 0, 0]);
      times.push(prev + piece);
      prev += piece;
      gap -= piece;
    }
    records.push([gap, bit, e.forward ? bit : 0]);
    times.push(tu);
    prev = tu;
  }

  // Peak load: the most records inside any 100 ms window.
  let peak = 0;
  for (let i = 0, j = 0; j < times.length; j++) {
    while (times[j] - times[i] >= 100_000) i++;
    peak = Math.max(peak, j - i + 1);
  }

  return {
    records,
    pulses,
    net,
    durationUs: prev,
    merged,
    shifted,
    saturated,
    peakRecordRate: peak * 10,
  };
}
