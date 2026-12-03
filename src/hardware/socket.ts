/**
 * The browser's end of the bridge: connect, wait for HELLO, stream one
 * run under the credit loop, collect DONE. The same conversation as
 * pi/bridge/send_move.py, in the page:
 *
 *   CHUNK 0..w-1 → START → (ACK → CHUNK)* → STOP → DONE
 *
 * At most `capacityChunks - 1` chunks are ever unconsumed, as in
 * send_move.py. Closing the socket during a run is an e-stop on the Pi.
 *
 * The page must be served over plain http (localhost, or the Pi itself):
 * an https page cannot open a ws:// connection.
 */
import {
  ERROR_NAMES,
  FRAME,
  PROTOCOL_VERSION,
  chunkFrame,
  parseAck,
  parseDone,
  parseError,
  parseHello,
  simpleFrame,
  type BridgeError,
  type BridgeRecord,
  type Done,
  type Hello,
} from "./protocol";

/** The subset of WebSocket the client uses, so tests can stand in a fake. */
export interface SocketLike {
  binaryType: BinaryType;
  readonly readyState: number;
  send(data: Uint8Array): void;
  close(): void;
  onopen: ((ev: Event) => void) | null;
  onmessage: ((ev: MessageEvent) => void) | null;
  onclose: ((ev: CloseEvent) => void) | null;
  onerror: ((ev: Event) => void) | null;
}

export interface ConnectOptions {
  /** Give up if no HELLO arrives in this time. Default 5 s. */
  timeoutMs?: number;
  /** Socket factory; defaults to the platform WebSocket. */
  socket?: (url: string) => SocketLike;
}

export interface RunProgress {
  /** Chunks sent so far. */
  sent: number;
  /** Chunks the Pi has turned into waves. */
  consumed: number;
  total: number;
}

export interface RunOptions {
  onProgress?: (p: RunProgress) => void;
  /** Called the moment START is sent: the motors begin within a few ms. */
  onStart?: () => void;
  /** Aborting sends ESTOP. */
  signal?: AbortSignal;
}

export interface RunResult {
  done: Done;
  /** An ERROR the bridge sent during the run, if any (DONE then says fault). */
  error?: BridgeError;
}

const OPEN = 1;

function toBytes(data: unknown): Uint8Array {
  if (data instanceof ArrayBuffer) return new Uint8Array(data);
  if (ArrayBuffer.isView(data)) return new Uint8Array(data.buffer, data.byteOffset, data.byteLength);
  throw new TypeError("the bridge sent a text frame; expected binary");
}

export class BridgeClient {
  readonly url: string;
  readonly hello: Hello;
  private readonly ws: SocketLike;
  private onFrame: ((frame: Uint8Array) => void) | null = null;
  private onClosed: (() => void) | null = null;
  private closed = false;
  /** Called once when the connection ends, whoever closed it. */
  onclose: (() => void) | null = null;

  private constructor(url: string, ws: SocketLike, hello: Hello) {
    this.url = url;
    this.ws = ws;
    this.hello = hello;
    ws.onmessage = (ev) => {
      try {
        this.onFrame?.(toBytes(ev.data));
      } catch (err) {
        console.error("bridge frame:", err);
      }
    };
    ws.onclose = () => {
      this.closed = true;
      this.onClosed?.();
      this.onclose?.();
    };
  }

  /** Open the socket and wait for the bridge's HELLO. */
  static connect(url: string, options: ConnectOptions = {}): Promise<BridgeClient> {
    const make = options.socket ?? ((u: string) => new WebSocket(u) as unknown as SocketLike);
    return new Promise((resolve, reject) => {
      let ws: SocketLike;
      try {
        ws = make(url);
      } catch (err) {
        reject(err instanceof Error ? err : new Error(String(err)));
        return;
      }
      ws.binaryType = "arraybuffer";
      let settled = false;
      const fail = (message: string) => {
        if (settled) return;
        settled = true;
        clearTimeout(timer);
        ws.onmessage = ws.onclose = ws.onerror = null;
        ws.close();
        reject(new Error(message));
      };
      const timer = setTimeout(() => fail(`no answer from ${url} within ${options.timeoutMs ?? 5000} ms`),
        options.timeoutMs ?? 5000);
      ws.onerror = () => fail(`cannot reach ${url}`);
      ws.onclose = () => fail(`${url} closed the connection`);
      ws.onmessage = (ev) => {
        if (settled) return;
        let frame: Uint8Array;
        try {
          frame = toBytes(ev.data);
        } catch (err) {
          fail((err as Error).message);
          return;
        }
        if (frame[0] === FRAME.ERROR) {
          const e = parseError(frame);
          fail(`the bridge refused: ${e.message} (${ERROR_NAMES[e.code] ?? e.code})`);
          return;
        }
        let hello: Hello;
        try {
          hello = parseHello(frame);
        } catch {
          fail("the first frame was not HELLO");
          return;
        }
        if (hello.version !== PROTOCOL_VERSION) {
          fail(`the bridge speaks protocol ${hello.version}, this page ${PROTOCOL_VERSION}`);
          return;
        }
        settled = true;
        clearTimeout(timer);
        ws.onerror = null;
        resolve(new BridgeClient(url, ws, hello));
      };
    });
  }

  get isOpen(): boolean {
    return !this.closed && this.ws.readyState === OPEN;
  }

  get busy(): boolean {
    return this.onFrame !== null;
  }

  /** Stream one run and resolve with the bridge's DONE. */
  run(records: readonly BridgeRecord[], options: RunOptions = {}): Promise<RunResult> {
    if (!this.isOpen) return Promise.reject(new Error("not connected"));
    if (this.busy) return Promise.reject(new Error("a run is already in progress"));
    if (records.length === 0) return Promise.reject(new RangeError("nothing to run: no records"));
    const allowed = (1 << this.hello.axes) - 1;
    for (const [dt, step, dir] of records) {
      if ((step | dir) & ~allowed) {
        return Promise.reject(new RangeError(`a record moves a motor beyond the bridge's ${this.hello.axes} axes`));
      }
      if (dt < this.hello.minDtUs) {
        return Promise.reject(new RangeError(`a record is ${dt} µs after the previous one; the bridge needs ${this.hello.minDtUs}`));
      }
    }

    const size = this.hello.maxRecords;
    const chunks: (readonly BridgeRecord[])[] = [];
    for (let i = 0; i < records.length; i += size) chunks.push(records.slice(i, i + size));
    const window = Math.max(1, this.hello.capacityChunks - 1);

    return new Promise((resolve, reject) => {
      let sent = 0;
      let consumed = 0;
      let stopSent = false;
      let error: BridgeError | undefined;
      let errorTimer: ReturnType<typeof setTimeout> | undefined;

      const finish = () => {
        this.onFrame = null;
        this.onClosed = null;
        clearTimeout(errorTimer);
        options.signal?.removeEventListener("abort", abort);
      };
      const abort = () => this.estop();
      const topUp = () => {
        while (sent < chunks.length && sent - consumed < window) {
          this.ws.send(chunkFrame(sent, chunks[sent]));
          sent++;
        }
        if (sent === chunks.length && !stopSent) {
          this.ws.send(simpleFrame(FRAME.STOP));
          stopSent = true;
        }
      };

      this.onFrame = (frame) => {
        switch (frame[0]) {
          case FRAME.ACK:
            consumed = parseAck(frame);
            topUp();
            options.onProgress?.({ sent, consumed, total: chunks.length });
            break;
          case FRAME.ERROR:
            error = parseError(frame);
            // During a run the bridge follows up with DONE fault. A chunk
            // rejected before START gets no DONE: stop and give up.
            clearTimeout(errorTimer);
            errorTimer = setTimeout(() => {
              this.estop();
              finish();
              reject(new Error(`bridge error: ${error?.message} (${ERROR_NAMES[error?.code ?? 0] ?? error?.code})`));
            }, 2000);
            break;
          case FRAME.DONE:
            finish();
            resolve({ done: parseDone(frame), error });
            break;
        }
      };
      this.onClosed = () => {
        finish();
        reject(new Error("the connection closed during the run; the Pi stopped the motors"));
      };
      options.signal?.addEventListener("abort", abort);

      topUp();
      this.ws.send(simpleFrame(FRAME.START));
      options.onStart?.();
      options.onProgress?.({ sent, consumed, total: chunks.length });
    });
  }

  /** Halt now: the Pi stops the wave, drops the step lines and disables
   * the drivers. The run still ends with a DONE (status estop). */
  estop(): void {
    if (this.isOpen) this.ws.send(simpleFrame(FRAME.ESTOP));
  }

  close(): void {
    this.ws.close();
  }
}

/** Compare a DONE with the plan: the Phase 0 gate, per axis. */
export function compareDone(
  done: Done,
  planned: { pulses: readonly number[]; net: readonly number[] },
): { match: boolean; axes: { pulses: number; plannedPulses: number; net: number; plannedNet: number; match: boolean }[] } {
  const axes = planned.pulses.map((plannedPulses, k) => {
    const pulses = done.pulses[k] ?? 0;
    const net = done.net[k] ?? 0;
    const plannedNet = planned.net[k];
    return { pulses, plannedPulses, net, plannedNet, match: pulses === plannedPulses && net === plannedNet };
  });
  // Axes the plan doesn't use must not have moved either.
  const extra = done.pulses.slice(planned.pulses.length).some((p) => p !== 0);
  return { match: done.status === 0 && !extra && axes.every((a) => a.match), axes };
}
