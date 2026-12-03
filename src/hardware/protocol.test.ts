import { describe, expect, it } from "vitest";
import {
  FRAME,
  chunkFrame,
  parseAck,
  parseDone,
  parseError,
  parseHello,
  simpleFrame,
} from "./protocol";

/**
 * The bytes below were printed by pi/bridge/protocol.py, the reference
 * implementation the Pi runs. If either side changes its layout, this
 * test is where the two stop agreeing.
 */
const hex = (s: string) => Uint8Array.from(s.split(" "), (b) => parseInt(b, 16));

describe("bridge protocol, against protocol.py's bytes", () => {
  it("parses HELLO", () => {
    expect(parseHello(hex("01 01 03 00 04 06 00 1e 00"))).toEqual({
      version: 1,
      axes: 3,
      maxRecords: 1024,
      capacityChunks: 6,
      minDtUs: 30,
    });
  });

  it("builds CHUNK frames byte for byte", () => {
    const frame = chunkFrame(5, [
      [30, 1, 1],
      [65535, 0, 0],
      [100, 7, 5],
    ]);
    expect(Array.from(frame)).toEqual(Array.from(hex("02 05 00 03 00 1e 00 01 01 ff ff 00 00 64 00 07 05")));
  });

  it("wraps the chunk sequence at 65,536", () => {
    expect(Array.from(chunkFrame(65536 + 2, [[30, 1, 0]]).subarray(1, 3))).toEqual([2, 0]);
  });

  it("refuses a dt that does not fit a u16", () => {
    expect(() => chunkFrame(0, [[65536, 1, 0]])).toThrow(RangeError);
    expect(() => chunkFrame(0, [[-1, 1, 0]])).toThrow(RangeError);
  });

  it("parses ACK, including counts above 16 bits", () => {
    expect(parseAck(hex("03 70 11 01 00"))).toBe(70000);
  });

  it("parses DONE with signed net steps", () => {
    const done = parseDone(
      hex(
        "07 00 01 09 19 00 00 e8 e2 43 00 00 19 00 00 00 00 00 00 00 00 00 00 00 00 00 00 64 00 00 00 9c ff ff ff",
      ),
    );
    expect(done).toEqual({
      status: 0,
      exact: true,
      records: 6409,
      elapsedUs: 4449000,
      pulses: [6400, 0, 100],
      net: [0, 0, -100],
    });
  });

  it("parses ERROR with its message", () => {
    const e = parseError(
      hex("08 06 61 6e 6f 74 68 65 72 20 68 6f 73 74 20 69 73 20 63 6f 6e 6e 65 63 74 65 64"),
    );
    expect(e).toEqual({ code: 6, message: "another host is connected" });
  });

  it("sends START, STOP and ESTOP as one byte", () => {
    expect(Array.from(simpleFrame(FRAME.START))).toEqual([4]);
    expect(Array.from(simpleFrame(FRAME.STOP))).toEqual([5]);
    expect(Array.from(simpleFrame(FRAME.ESTOP))).toEqual([6]);
  });

  it("rejects frames of the wrong type or length", () => {
    expect(() => parseHello(hex("03 70 11 01 00"))).toThrow();
    expect(() => parseAck(hex("03 70 11"))).toThrow();
    expect(() => parseDone(hex("07 00 01 09"))).toThrow();
  });
});
