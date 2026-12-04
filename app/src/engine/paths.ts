// paths.bin in TypeScript: how the app hands paths to the engine and reads
// them back. The format is documented in crates/engine/src/paths.rs; this is
// its twin, byte for byte.

/** One polyline: a pen, and points as x, y pairs in micrometres. */
export interface Path {
  pen: number;
  /** x0, y0, x1, y1, …: at least one point. */
  points: Int32Array;
}

const MAGIC = [0x4c, 0x50, 0x50, 0x41]; // "LPPA"
const VERSION = 1;
const MAX_COORD = 2 ** 30;

/** FNV-1a, 32-bit, as the engine's `hash::fnv1a32`. */
export function fnv1a32(bytes: Uint8Array): number {
  let h = 0x811c9dc5;
  for (const b of bytes) h = Math.imul(h ^ b, 0x01000193);
  return h >>> 0;
}

/** Grows as bytes are written. */
class Writer {
  bytes = new Uint8Array(256);
  length = 0;

  push(b: number): void {
    if (this.length === this.bytes.length) {
      const bigger = new Uint8Array(this.bytes.length * 2);
      bigger.set(this.bytes);
      this.bytes = bigger;
    }
    this.bytes[this.length++] = b;
  }

  /** LEB128 of a non-negative integer below 2^35, with arithmetic: bitwise operators are 32-bit. */
  varint(v: number): void {
    while (v >= 0x80) {
      this.push((v % 0x80) | 0x80);
      v = Math.floor(v / 0x80);
    }
    this.push(v);
  }
}

const zigzag = (d: number) => (d >= 0 ? 2 * d : -2 * d - 1);
const unzigzag = (z: number) => (z % 2 === 0 ? z / 2 : -(z + 1) / 2);

/** paths.bin for `paths`. Throws for an empty path, a pen outside 0–255 or a coordinate beyond ±2^30 µm. */
export function encodePaths(paths: readonly Path[]): Uint8Array {
  const w = new Writer();
  for (const b of MAGIC) w.push(b);
  w.push(VERSION);
  w.push(0);
  w.push(0);
  w.push(0);
  w.varint(paths.length);
  w.varint(paths.reduce((n, p) => n + p.points.length / 2, 0));
  let px = 0;
  let py = 0;
  for (const [i, p] of paths.entries()) {
    if (!Number.isInteger(p.pen) || p.pen < 0 || p.pen > 255) throw new RangeError(`path ${i}: pen ${p.pen}`);
    if (p.points.length < 2 || p.points.length % 2 !== 0) throw new RangeError(`path ${i}: needs whole points, at least one`);
    w.varint(p.pen);
    w.varint(p.points.length / 2);
    for (let k = 0; k < p.points.length; k += 2) {
      const x = p.points[k];
      const y = p.points[k + 1];
      if (Math.abs(x) > MAX_COORD || Math.abs(y) > MAX_COORD) throw new RangeError(`path ${i}: a point beyond ±2^30 µm`);
      w.varint(zigzag(x - px));
      w.varint(zigzag(y - py));
      px = x;
      py = y;
    }
  }
  const sum = fnv1a32(w.bytes.subarray(0, w.length));
  for (let k = 0; k < 4; k++) w.push((sum >>> (8 * k)) & 0xff);
  return w.bytes.slice(0, w.length);
}

/**
 * The paths in a paths.bin. Throws, saying why, for a paths.bin the engine would refuse, but for
 * its limits on the counts: those are the engine's alone.
 */
export function decodePaths(bin: Uint8Array): Path[] {
  const fail = (why: string): never => {
    throw new Error(`paths.bin: ${why}`);
  };
  if (bin.length < 14) fail("cut off");
  const body = bin.subarray(0, bin.length - 4);
  if (MAGIC.some((b, i) => body[i] !== b)) fail("not a paths.bin");
  const view = new DataView(bin.buffer, bin.byteOffset, bin.byteLength);
  const stored = view.getUint32(bin.length - 4, true);
  if (stored !== fnv1a32(body)) fail("checksum mismatch (damaged or cut off)");
  if (view.getUint16(4, true) !== VERSION) fail(`format version ${view.getUint16(4, true)}`);
  if (view.getUint16(6, true) !== 0) fail("unknown flags");
  let at = 8;
  const varint = (): number => {
    const start = at;
    let v = 0;
    for (let i = 0; i < 5; i++) {
      if (at >= body.length) fail("cut off");
      const b = body[at++];
      v += (b & 0x7f) * 2 ** (7 * i);
      if ((b & 0x80) === 0) {
        if (b === 0 && i > 0) fail(`bad number at byte ${start}`);
        return v;
      }
    }
    return fail(`bad number at byte ${start}`);
  };
  const count = varint();
  let left = varint();
  if (count * 2 + left * 2 > body.length - at) fail("cut off");
  const paths: Path[] = [];
  let px = 0;
  let py = 0;
  for (let i = 0; i < count; i++) {
    const pen = varint();
    if (pen > 255) fail(`path ${i} has pen ${pen}`);
    const n = varint();
    if (n === 0) fail(`path ${i} has no points`);
    if (n > left) fail("the paths' points don't add up to the count");
    left -= n;
    const points = new Int32Array(2 * n);
    for (let k = 0; k < n; k++) {
      px += unzigzag(varint());
      py += unzigzag(varint());
      if (Math.abs(px) > MAX_COORD || Math.abs(py) > MAX_COORD) fail(`path ${i} goes beyond ±2^30 µm`);
      points[2 * k] = px;
      points[2 * k + 1] = py;
    }
    paths.push({ pen, points });
  }
  if (left !== 0) fail("the paths' points don't add up to the count");
  if (at !== body.length) fail(`${body.length - at} bytes after the last path`);
  return paths;
}
