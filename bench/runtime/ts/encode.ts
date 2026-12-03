// The plan to CoreXY step records: per-step times on the 20 kHz grid, two
// motors merged into (dt µs, step mask, direction mask) records.
//
// State lives in a class and helpers are plain functions: closures that write
// captured variables in hot loops make V8 box numbers.
import { fnv1a, round } from "./common.ts";
import type { Plan } from "./plan.ts";

const STEPS_PER_MM = 40;
const TICK_HZ = 20000;
const TICK_US = 50;
const KEEP_ALIVE_US = 65500;

export interface Encoded {
  bytes: Uint8Array;
  length: number;
  records: number;
  sumDt: number;
  fnv: number;
}

function timeAt(p: Plan, i: number, s: number): number {
  const a = p.acc[i];
  const v0 = p.v0[i];
  const vp = p.vp[i];
  const sAcc = p.sAcc[i];
  if (s <= sAcc) return (Math.sqrt(v0 * v0 + 2 * a * s) - v0) / a;
  const sCr = p.sCr[i];
  if (s <= sAcc + sCr) return p.tAcc[i] + (s - sAcc) / vp;
  const sd = s - sAcc - sCr;
  return p.tAcc[i] + p.tCr[i] + (vp - Math.sqrt(Math.max(0, vp * vp - 2 * a * sd))) / a;
}

class RecordWriter {
  bytes = new Uint8Array(1 << 20);
  length = 0;
  records = 0;
  sumDt = 0;
  lastTick = 0;

  push(dt: number, mask: number, dir: number): void {
    if (this.length + 4 > this.bytes.length) {
      const grown = new Uint8Array(this.bytes.length * 2);
      grown.set(this.bytes);
      this.bytes = grown;
    }
    const b = this.bytes;
    const o = this.length;
    b[o] = dt & 255;
    b[o + 1] = dt >>> 8;
    b[o + 2] = mask;
    b[o + 3] = dir;
    this.length = o + 4;
    this.records++;
    this.sumDt += dt;
  }

  emit(tick: number, mask: number, dir: number): void {
    if (tick < this.lastTick) tick = this.lastTick;
    let dt = (tick - this.lastTick) * TICK_US;
    while (dt > KEEP_ALIVE_US) {
      this.push(KEEP_ALIVE_US, 0, dir);
      dt -= KEEP_ALIVE_US;
    }
    this.push(dt, mask, dir);
    this.lastTick = tick;
  }
}

/** Step ticks of one motor over segment i, into `out`; returns how many.
 * `last[motor]` holds the motor's last tick and is updated. */
function steps(p: Plan, i: number, last: Int32Array, motor: number, pos: number, c0: number, c1: number,
  target: number, out: Int32Array): number {
  const n = Math.abs(target - pos);
  if (n === 0) return 0;
  const d = target > pos ? 1 : -1;
  const L = p.len[i];
  const t0 = p.tStart[i];
  let lt = last[motor];
  for (let j = 1; j <= n; j++) {
    const c = pos + d * (j - 0.5);
    let s = (L * (c - c0)) / (c1 - c0);
    if (s < 0) s = 0;
    else if (s > L) s = L;
    let tick = round((t0 + timeAt(p, i, s)) * TICK_HZ);
    if (tick <= lt) tick = lt + 1;
    lt = tick;
    out[j - 1] = tick;
  }
  last[motor] = lt;
  return n;
}

export function encodePlan(p: Plan): Encoded {
  const w = new RecordWriter();
  let dirA = 1;
  let dirB = 1;
  let posA = 0;
  let posB = 0;
  const last = new Int32Array([-1, -1]);
  let ticksA = new Int32Array(1 << 16);
  let ticksB = new Int32Array(1 << 16);

  for (let i = 0; i < p.n; i++) {
    if (p.len[i] < 1e-9) continue;
    const a0 = STEPS_PER_MM * (p.x0[i] + p.y0[i]);
    const a1 = STEPS_PER_MM * (p.x1[i] + p.y1[i]);
    const b0 = STEPS_PER_MM * (p.x0[i] - p.y0[i]);
    const b1 = STEPS_PER_MM * (p.x1[i] - p.y1[i]);
    const ta = round(a1);
    const tb = round(b1);
    const need = Math.max(Math.abs(ta - posA), Math.abs(tb - posB));
    if (need > ticksA.length) {
      ticksA = new Int32Array(need * 2);
      ticksB = new Int32Array(need * 2);
    }
    const na = steps(p, i, last, 0, posA, a0, a1, ta, ticksA);
    const nb = steps(p, i, last, 1, posB, b0, b1, tb, ticksB);
    if (na > 0) dirA = ta > posA ? 1 : 0;
    if (nb > 0) dirB = tb > posB ? 1 : 0;
    posA = ta;
    posB = tb;
    const dir = dirA | (dirB << 1);
    let ia = 0;
    let ib = 0;
    while (ia < na || ib < nb) {
      if (ib >= nb || (ia < na && ticksA[ia] < ticksB[ib])) w.emit(ticksA[ia++], 1, dir);
      else if (ia >= na || ticksB[ib] < ticksA[ia]) w.emit(ticksB[ib++], 2, dir);
      else {
        w.emit(ticksA[ia], 3, dir);
        ia++;
        ib++;
      }
    }
  }
  return { bytes: w.bytes, length: w.length, records: w.records, sumDt: w.sumDt, fnv: fnv1a(w.bytes, w.length) };
}
