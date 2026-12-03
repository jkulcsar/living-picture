// The look-ahead motion plan: trapezoidal speed profiles with junction speeds.
import type { Drawing } from "./common.ts";

const V_DOWN = 50;
const A_DOWN = 200;
const JUNCTION_DEV = 0.05;
const V_UP = 60;
const A_UP = 400;
const DWELL = 0.12;

/** Segments as parallel typed arrays (struct of arrays). */
export interface Plan {
  n: number;
  x0: Float64Array;
  y0: Float64Array;
  x1: Float64Array;
  y1: Float64Array;
  len: Float64Array;
  v0: Float64Array;
  v1: Float64Array;
  vp: Float64Array;
  acc: Float64Array;
  tStart: Float64Array;
  sAcc: Float64Array;
  sCr: Float64Array;
  tAcc: Float64Array;
  tCr: Float64Array;
  tDec: Float64Array;
  totalTime: number;
  sumVp: number;
}

export function planDrawing(d: Drawing): Plan {
  const cap = d.paths * d.points;
  const f = () => new Float64Array(cap);
  const p: Plan = {
    n: 0, x0: f(), y0: f(), x1: f(), y1: f(), len: f(), v0: f(), v1: f(), vp: f(), acc: f(),
    tStart: f(), sAcc: f(), sCr: f(), tAcc: f(), tCr: f(), tDec: f(), totalTime: 0, sumVp: 0,
  };
  const m = d.points - 1;
  const L = new Float64Array(m);
  const ux = new Float64Array(m);
  const uy = new Float64Array(m);
  const v2 = new Float64Array(m + 1);
  let t = 0;
  let px = 0;
  let py = 0;

  const add = (x0: number, y0: number, x1: number, y1: number, len: number,
    v0sq: number, v1sq: number, V: number, A: number) => {
    const i = p.n++;
    const v0 = Math.sqrt(v0sq);
    const v1 = Math.sqrt(v1sq);
    const vp2 = Math.min(V * V, (2 * A * len + v0sq + v1sq) / 2);
    const vp = Math.sqrt(vp2);
    const sAcc = (vp2 - v0sq) / (2 * A);
    const sDec = (vp2 - v1sq) / (2 * A);
    const sCr = Math.max(0, len - sAcc - sDec);
    const tAcc = (vp - v0) / A;
    const tDec = (vp - v1) / A;
    const tCr = sCr > 0 ? sCr / vp : 0;
    p.x0[i] = x0; p.y0[i] = y0; p.x1[i] = x1; p.y1[i] = y1; p.len[i] = len;
    p.v0[i] = v0; p.v1[i] = v1; p.vp[i] = vp; p.acc[i] = A; p.tStart[i] = t;
    p.sAcc[i] = sAcc; p.sCr[i] = sCr; p.tAcc[i] = tAcc; p.tCr[i] = tCr; p.tDec[i] = tDec;
    t += tAcc + tCr + tDec;
    p.sumVp += vp;
  };

  const { xs, ys } = d;
  for (let path = 0; path < d.paths; path++) {
    const o = path * d.points;
    const sx = xs[o];
    const sy = ys[o];
    const tl = Math.sqrt((sx - px) * (sx - px) + (sy - py) * (sy - py));
    if (tl >= 1e-9) add(px, py, sx, sy, tl, 0, 0, V_UP, A_UP);
    t += DWELL;
    for (let i = 0; i < m; i++) {
      const dx = xs[o + i + 1] - xs[o + i];
      const dy = ys[o + i + 1] - ys[o + i];
      const l = Math.sqrt(dx * dx + dy * dy);
      L[i] = l;
      if (l < 1e-9) {
        ux[i] = 0;
        uy[i] = 0;
      } else {
        ux[i] = dx / l;
        uy[i] = dy / l;
      }
    }
    const vmax2 = V_DOWN * V_DOWN;
    v2[0] = 0;
    v2[m] = 0;
    for (let i = 1; i < m; i++) {
      const c = -(ux[i - 1] * ux[i] + uy[i - 1] * uy[i]);
      const s = Math.sqrt(0.5 * (1 - c));
      v2[i] = s > 0.999999 ? vmax2 : Math.min(vmax2, (A_DOWN * JUNCTION_DEV * s) / (1 - s));
    }
    for (let i = m - 1; i >= 0; i--) v2[i] = Math.min(v2[i], v2[i + 1] + 2 * A_DOWN * L[i]);
    for (let i = 0; i < m; i++) v2[i + 1] = Math.min(v2[i + 1], v2[i] + 2 * A_DOWN * L[i]);
    for (let i = 0; i < m; i++) {
      add(xs[o + i], ys[o + i], xs[o + i + 1], ys[o + i + 1], L[i], v2[i], v2[i + 1], V_DOWN, A_DOWN);
    }
    t += DWELL;
    px = xs[o + m];
    py = ys[o + m];
  }
  p.totalTime = t;
  return p;
}
