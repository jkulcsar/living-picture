// Shared by the tasks: the random numbers, rounding, the checksum hash and
// the mock drawing. See ../README.md for the specification both languages follow.

/** xorshift32: the same bits in TypeScript and Rust. */
export function xorshift(seed: number): () => number {
  let x = seed >>> 0 || 1;
  return () => {
    x ^= x << 13;
    x ^= x >>> 17;
    x ^= x << 5;
    x >>>= 0;
    return x / 4294967296;
  };
}

/** Round half up, the same in both languages. */
export const round = (v: number): number => Math.floor(v + 0.5);

/** FNV-1a, 32-bit. */
export function fnv1a(bytes: Uint8Array, length = bytes.length): number {
  let h = 2166136261;
  for (let i = 0; i < length; i++) {
    h ^= bytes[i];
    h = Math.imul(h, 16777619) >>> 0;
  }
  return h >>> 0;
}

export interface Drawing {
  xs: Float64Array;
  ys: Float64Array;
  paths: number;
  points: number;
}

export const AREA_W = 420;
export const AREA_H = 297;

/** Random smooth walks inside the A3 area, one per path. */
export function makeDrawing(paths: number, points: number, seed = 1): Drawing {
  const W = AREA_W;
  const H = AREA_H;
  const r = xorshift(seed);
  const xs = new Float64Array(paths * points);
  const ys = new Float64Array(paths * points);
  for (let p = 0; p < paths; p++) {
    let x = 10 + r() * (W - 20);
    let y = 10 + r() * (H - 20);
    let dx = r() - 0.5;
    let dy = r() - 0.5;
    let n = Math.sqrt(dx * dx + dy * dy);
    if (n < 1e-9) {
      dx = 1;
      dy = 0;
    } else {
      dx /= n;
      dy /= n;
    }
    const o = p * points;
    xs[o] = x;
    ys[o] = y;
    for (let i = 1; i < points; i++) {
      const k = (r() - 0.5) * 0.6;
      const ndx = dx - dy * k;
      const ndy = dy + dx * k;
      n = Math.sqrt(ndx * ndx + ndy * ndy);
      dx = ndx / n;
      dy = ndy / n;
      const step = 0.5 + r() * 1.5;
      x += dx * step;
      y += dy * step;
      if (x < 5 || x > W - 5) {
        dx = -dx;
        x = Math.min(Math.max(x, 5), W - 5);
      }
      if (y < 5 || y > H - 5) {
        dy = -dy;
        y = Math.min(Math.max(y, 5), H - 5);
      }
      xs[o + i] = x;
      ys[o + i] = y;
    }
  }
  return { xs, ys, paths, points };
}
