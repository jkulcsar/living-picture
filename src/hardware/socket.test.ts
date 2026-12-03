import { describe, expect, it } from "vitest";
import { planPath } from "../planner/path";
import { LAWS } from "../trajectory";
import { encodePlannedPath, stepsPerRadian } from "./encode";
import { FRAME, RECORD_BYTES, type BridgeRecord } from "./protocol";
import { BridgeClient, compareDone, type SocketLike } from "./socket";

/**
 * A stand-in for the Pi bridge that keeps the protocol's rules: HELLO on
 * connect, sequence numbers, the in-flight limit, ACK per consumed chunk,
 * DONE with per-axis counts. It fails the test on any violation, so the
 * client is checked against the rules rather than against itself.
 */
class FakeBridge implements SocketLike {
  binaryType: BinaryType = "blob";
  readyState = 0;
  onopen: ((ev: Event) => void) | null = null;
  onmessage: ((ev: MessageEvent) => void) | null = null;
  onclose: ((ev: CloseEvent) => void) | null = null;
  onerror: ((ev: Event) => void) | null = null;

  readonly capacity = 3;
  readonly maxRecords = 64;
  received: BridgeRecord[][] = [];
  consumed = 0;
  started = false;
  stopped = false;
  violations: string[] = [];
  maxInFlight = 0;
  frames: number[] = [];
  private timer: ReturnType<typeof setInterval> | undefined;
  private readonly axes: number;
  private readonly refuse: boolean;

  constructor(axes = 3, refuse = false) {
    this.axes = axes;
    this.refuse = refuse;
    setTimeout(() => {
      this.readyState = 1;
      this.onopen?.(new Event("open"));
      if (this.refuse) {
        const msg = new TextEncoder().encode("another host is connected");
        this.deliver(Uint8Array.of(FRAME.ERROR, 6, ...msg));
        return;
      }
      this.deliver(Uint8Array.of(FRAME.HELLO, 1, this.axes, this.maxRecords, 0, this.capacity, 0, 30, 0));
    }, 1);
  }

  private deliver(bytes: Uint8Array) {
    const copy = bytes.slice();
    this.onmessage?.({ data: copy.buffer } as MessageEvent);
  }

  send(data: Uint8Array): void {
    const type = data[0];
    this.frames.push(type);
    if (type === FRAME.CHUNK) {
      const v = new DataView(data.buffer, data.byteOffset, data.byteLength);
      const seq = v.getUint16(1, true);
      const n = v.getUint16(3, true);
      if (seq !== this.received.length) this.violations.push(`seq ${seq}, expected ${this.received.length}`);
      if (n > this.maxRecords) this.violations.push(`chunk of ${n}`);
      if (this.stopped) this.violations.push("chunk after STOP");
      const recs: BridgeRecord[] = [];
      for (let i = 0; i < n; i++) {
        const at = 5 + i * RECORD_BYTES;
        recs.push([v.getUint16(at, true), v.getUint8(at + 2), v.getUint8(at + 3)]);
      }
      this.received.push(recs);
      const inFlight = this.received.length - this.consumed;
      this.maxInFlight = Math.max(this.maxInFlight, inFlight);
      if (inFlight > this.capacity) this.violations.push(`overflow: ${inFlight} in flight`);
    } else if (type === FRAME.START) {
      this.started = true;
      this.timer = setInterval(() => this.play(), 2);
    } else if (type === FRAME.STOP) {
      this.stopped = true;
    } else if (type === FRAME.ESTOP) {
      this.finish(1);
    }
  }

  private play() {
    if (this.consumed < this.received.length) {
      this.consumed++;
      const ack = new Uint8Array(5);
      new DataView(ack.buffer).setUint32(1, this.consumed, true);
      ack[0] = FRAME.ACK;
      this.deliver(ack);
    } else if (this.stopped) {
      this.finish(0);
    }
  }

  private finish(status: number) {
    clearInterval(this.timer);
    const pulses = new Array(this.axes).fill(0);
    const net = new Array(this.axes).fill(0);
    let records = 0;
    for (const chunk of this.received.slice(0, this.consumed)) {
      for (const [, step, dir] of chunk) {
        records++;
        for (let k = 0; k < this.axes; k++) {
          if (step & (1 << k)) {
            pulses[k]++;
            net[k] += dir & (1 << k) ? 1 : -1;
          }
        }
      }
    }
    const done = new Uint8Array(11 + 8 * this.axes);
    const v = new DataView(done.buffer);
    done[0] = FRAME.DONE;
    done[1] = status;
    done[2] = 1;
    v.setUint32(3, records, true);
    pulses.forEach((p, k) => {
      v.setUint32(11 + 8 * k, p, true);
      v.setInt32(15 + 8 * k, net[k], true);
    });
    this.deliver(done);
  }

  close(): void {
    clearInterval(this.timer);
    this.readyState = 3;
    this.onclose?.({} as CloseEvent);
  }
}

const LIMITS = { maxVelocity: 1.5, maxAcceleration: 3 };
const SPR = stepsPerRadian(200, 16);
const run = encodePlannedPath(
  planPath({
    waypoints: [
      [0, 0, 0],
      [0.8, -0.6, 0.4],
      [0, 0, 0],
    ],
    laws: [LAWS.quintic, LAWS.quintic],
    limits: [LIMITS, LIMITS, LIMITS],
  }),
  [0, 1, 2].map((joint) => ({ joint, stepsPerUnit: SPR })),
);

describe("BridgeClient", () => {
  it("streams a run under the credit rules and reports a matching DONE", async () => {
    let fake!: FakeBridge;
    const client = await BridgeClient.connect("ws://fake", { socket: () => (fake = new FakeBridge()) });
    expect(client.hello).toEqual({ version: 1, axes: 3, maxRecords: 64, capacityChunks: 3, minDtUs: 30 });
    let started = 0;
    const progress: number[] = [];
    const result = await client.run(run.records, {
      onStart: () => started++,
      onProgress: (p) => progress.push(p.consumed),
    });
    expect(fake.violations).toEqual([]);
    expect(fake.maxInFlight).toBeLessThanOrEqual(fake.capacity - 1);
    expect(fake.received.flat()).toEqual(run.records);
    expect(started).toBe(1);
    expect(progress[progress.length - 1]).toBe(Math.ceil(run.records.length / 64));
    const verdict = compareDone(result.done, run);
    expect(verdict.match).toBe(true);
    // The frame order: chunks, START, more chunks, then STOP exactly once.
    expect(fake.frames.filter((f) => f === FRAME.START)).toHaveLength(1);
    expect(fake.frames.filter((f) => f === FRAME.STOP)).toHaveLength(1);
    client.close();
  });

  it("e-stops on abort and resolves with the estop DONE", async () => {
    const client = await BridgeClient.connect("ws://fake", { socket: () => new FakeBridge() });
    const controller = new AbortController();
    const pending = client.run(run.records, {
      onProgress: (p) => {
        if (p.consumed === 2) controller.abort();
      },
      signal: controller.signal,
    });
    const { done } = await pending;
    expect(done.status).toBe(1);
    expect(compareDone(done, run).match).toBe(false);
    client.close();
  });

  it("rejects a run when the connection drops", async () => {
    let fake!: FakeBridge;
    const client = await BridgeClient.connect("ws://fake", { socket: () => (fake = new FakeBridge()) });
    const pending = client.run(run.records);
    setTimeout(() => fake.close(), 5);
    await expect(pending).rejects.toThrow(/closed/);
  });

  it("surfaces a refusal from a busy bridge", async () => {
    await expect(
      BridgeClient.connect("ws://fake", { socket: () => new FakeBridge(3, true) }),
    ).rejects.toThrow(/another host is connected/);
  });

  it("checks records against HELLO before sending anything", async () => {
    let fake!: FakeBridge;
    const client = await BridgeClient.connect("ws://fake", { socket: () => (fake = new FakeBridge(2)) });
    await expect(client.run([[100, 0b100, 0]])).rejects.toThrow(/beyond/);
    await expect(client.run([[10, 0b1, 0]])).rejects.toThrow(/needs 30/);
    expect(fake.frames).toEqual([]);
    client.close();
  });
});
