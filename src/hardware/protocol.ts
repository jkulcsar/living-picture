/**
 * Binary frames between the browser and the Pi bridge — the TypeScript
 * twin of pi/bridge/protocol.py. One frame per binary WebSocket message,
 * all integers little-endian; the byte layout is specified in
 * pi/bridge/PROTOCOL.md and must stay identical on both sides.
 */

export const PROTOCOL_VERSION = 1;

export const FRAME = {
  HELLO: 1,
  CHUNK: 2,
  ACK: 3,
  START: 4,
  STOP: 5,
  ESTOP: 6,
  DONE: 7,
  ERROR: 8,
} as const;

/** DONE status codes. */
export const STATUS = {
  COMPLETED: 0,
  ESTOPPED: 1,
  DISCONNECTED: 2,
  UNDERRUN: 3,
  FAULT: 4,
} as const;

export const STATUS_NAMES: Record<number, string> = {
  0: "completed",
  1: "estop",
  2: "disconnected",
  3: "underrun",
  4: "fault",
};

/** ERROR codes. */
export const ERROR_NAMES: Record<number, string> = {
  1: "bad frame",
  2: "sequence",
  3: "overflow",
  4: "dt too short",
  5: "bad mask",
  6: "busy",
  7: "pigpio",
  8: "state",
};

/** One record: `dt_us` since the previous record, then which axes step
 * and in which direction (bit i = axis i; 1 = forward). */
export type BridgeRecord = readonly [dtUs: number, stepMask: number, dirMask: number];

export const RECORD_BYTES = 4;
/** Longest gap one record can carry; longer gaps need keep-alive records. */
export const MAX_DT_US = 0xffff;

export interface Hello {
  version: number;
  axes: number;
  maxRecords: number;
  capacityChunks: number;
  minDtUs: number;
}

export interface Done {
  status: number;
  exact: boolean;
  records: number;
  elapsedUs: number;
  pulses: number[];
  net: number[];
}

export interface BridgeError {
  code: number;
  message: string;
}

// ---------- encoders ----------

export function chunkFrame(seq: number, records: readonly BridgeRecord[]): Uint8Array {
  const buf = new Uint8Array(5 + records.length * RECORD_BYTES);
  const view = new DataView(buf.buffer);
  view.setUint8(0, FRAME.CHUNK);
  view.setUint16(1, seq & 0xffff, true);
  view.setUint16(3, records.length, true);
  records.forEach(([dt, step, dir], i) => {
    const at = 5 + i * RECORD_BYTES;
    if (!Number.isInteger(dt) || dt < 0 || dt > MAX_DT_US) {
      throw new RangeError(`record ${i}: dt ${dt} µs does not fit a u16`);
    }
    view.setUint16(at, dt, true);
    view.setUint8(at + 2, step);
    view.setUint8(at + 3, dir);
  });
  return buf;
}

export function simpleFrame(type: typeof FRAME.START | typeof FRAME.STOP | typeof FRAME.ESTOP): Uint8Array {
  return Uint8Array.of(type);
}

// ---------- decoders ----------

export function frameType(frame: Uint8Array): number {
  if (frame.length === 0) throw new RangeError("empty frame");
  return frame[0];
}

function viewOf(frame: Uint8Array): DataView {
  return new DataView(frame.buffer, frame.byteOffset, frame.byteLength);
}

export function parseHello(frame: Uint8Array): Hello {
  if (frame.length !== 9 || frame[0] !== FRAME.HELLO) throw new RangeError("not a HELLO frame");
  const v = viewOf(frame);
  return {
    version: v.getUint8(1),
    axes: v.getUint8(2),
    maxRecords: v.getUint16(3, true),
    capacityChunks: v.getUint16(5, true),
    minDtUs: v.getUint16(7, true),
  };
}

export function parseAck(frame: Uint8Array): number {
  if (frame.length !== 5 || frame[0] !== FRAME.ACK) throw new RangeError("not an ACK frame");
  return viewOf(frame).getUint32(1, true);
}

export function parseDone(frame: Uint8Array): Done {
  if (frame.length < 11 || frame[0] !== FRAME.DONE || (frame.length - 11) % 8 !== 0) {
    throw new RangeError("not a DONE frame");
  }
  const v = viewOf(frame);
  const pulses: number[] = [];
  const net: number[] = [];
  for (let at = 11; at < frame.length; at += 8) {
    pulses.push(v.getUint32(at, true));
    net.push(v.getInt32(at + 4, true));
  }
  return {
    status: v.getUint8(1),
    exact: v.getUint8(2) === 1,
    records: v.getUint32(3, true),
    elapsedUs: v.getUint32(7, true),
    pulses,
    net,
  };
}

export function parseError(frame: Uint8Array): BridgeError {
  if (frame.length < 2 || frame[0] !== FRAME.ERROR) throw new RangeError("not an ERROR frame");
  return { code: frame[1], message: new TextDecoder().decode(frame.subarray(2)) };
}
