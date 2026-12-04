// paths.bin in TypeScript: the same bytes as the engine's (crates/engine/src/paths.rs).

import { describe, expect, it } from "vitest";
import { decodePaths, encodePaths, fnv1a32, type Path } from "./paths.ts";

const path = (pen: number, ...xy: number[]): Path => ({ pen, points: new Int32Array(xy) });

describe("paths.bin", () => {
  it("hashes as the engine's FNV-1a", () => {
    expect(fnv1a32(new Uint8Array())).toBe(0x811c9dc5);
    expect(fnv1a32(new TextEncoder().encode("foobar"))).toBe(0xbf9cf968);
  });

  it("encodes byte for byte as the engine does", () => {
    // The engine's own known encoding (paths.rs, the_format_round_trips).
    const bin = encodePaths([path(0, 1, -1, 65, -1), path(2, 0, 0)]);
    const body = [0x4c, 0x50, 0x50, 0x41, 1, 0, 0, 0, 2, 3, 0, 2, 2, 1, 0x80, 1, 0, 2, 1, 0x81, 1, 2];
    expect([...bin.subarray(0, bin.length - 4)]).toEqual(body);
    expect(new DataView(bin.buffer).getUint32(bin.length - 4, true)).toBe(fnv1a32(new Uint8Array(body)));
  });

  it("round-trips, extremes included", () => {
    const far = 2 ** 30;
    const paths = [path(0, far, -far, -far, far), path(255, -5, 7), path(1, 0, 0, 1, 1, 2, 2)];
    expect(decodePaths(encodePaths(paths))).toEqual(paths);
    expect(decodePaths(encodePaths([]))).toEqual([]);
  });

  it("refuses what the engine refuses", () => {
    expect(() => encodePaths([path(0)])).toThrow(/at least one/);
    expect(() => encodePaths([path(256, 0, 0)])).toThrow(/pen/);
    expect(() => encodePaths([path(0, 2 ** 30 + 1, 0)])).toThrow(/beyond/);
    const good = encodePaths([path(0, 0, 0, 1_000, 0, 1_000, 1_000), path(1, -5, 7)]);
    for (let n = 0; n < good.length; n++) expect(() => decodePaths(good.subarray(0, n))).toThrow();
    for (let bit = 0; bit < good.length * 8; bit++) {
      const b = good.slice();
      b[bit >> 3] ^= 1 << (bit & 7);
      expect(() => decodePaths(b), `bit ${bit}`).toThrow();
    }
  });
});
