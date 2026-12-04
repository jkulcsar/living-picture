// The engine in WebAssembly: the JavaScript half of engine-wasm's ABI
// (crates/engine-wasm/src/lib.rs, which describes it). It runs in the app's
// Web Worker, and in Node for the tests.

/** What engine-wasm exports. */
export interface Exports {
  memory: WebAssembly.Memory;
  lp_alloc(len: number): number;
  lp_free(ptr: number, len: number): void;
  lp_version(): number;
  lp_mulberry32(ptr: number, len: number): number;
  lp_libm(ptr: number, len: number): number;
  lp_job_start(kind: number, ptr: number, len: number): number;
  lp_job_step(handle: number, n: number): number;
  lp_job_finish(handle: number): number;
  lp_job_drop(handle: number): number;
  lp_jobs(): number;
  lp_panic_message(): number;
  lp_test_trap(): void;
}

/** The ABI version this file speaks. */
export const ABI = 1;

/** Job kinds. */
export const JOB_GOLDEN = 1;

/** The maths probe's functions, in the engine's order (`Function::ALL`). */
export const MATHS_FUNCTIONS = ["sin", "cos", "exp", "ln", "atan2", "pow", "hypot"] as const;
export type MathsFunction = (typeof MATHS_FUNCTIONS)[number];
const ARITY: Record<MathsFunction, 1 | 2> = { sin: 1, cos: 1, exp: 1, ln: 1, atan2: 2, pow: 2, hypot: 2 };

/** The engine refused a call: bad input, or no such job. The instance is fine. */
export class EngineError extends Error {
  name = "EngineError";
}

/** The engine trapped: a panic, or memory ran out. This instance can't be used again. */
export class EngineTrap extends Error {
  name = "EngineTrap";
}

export interface Versions {
  engine: string;
  abi: number;
}

export interface Progress {
  done: number;
  total: number;
  finished: boolean;
  /** The part the next unit belongs to: when it changes, the next step is sized afresh (Job::step). */
  part: number;
}

/** A job's step: its progress, and whatever it made since the last step. */
export interface Step extends Progress {
  payload: Uint8Array;
}

const decoder = new TextDecoder();

/** One instance of the engine. After a trap it is dead; `EngineHost` makes another. */
export class Engine {
  readonly exports: Exports;
  #dead = false;

  constructor(instance: WebAssembly.Instance) {
    this.exports = instance.exports as unknown as Exports;
  }

  get dead(): boolean {
    return this.#dead;
  }

  version(): Versions {
    return JSON.parse(decoder.decode(this.#result(() => this.exports.lp_version())));
  }

  /** mulberry32's first `count` outputs for `seed`: 8 bytes in, `4 × count` out. */
  mulberry32(seed: number, count: number): Uint32Array {
    const out = this.#call(this.exports.lp_mulberry32, bytes(new Uint32Array([seed >>> 0, count >>> 0])));
    return new Uint32Array(out.buffer, out.byteOffset, out.byteLength / 4);
  }

  /** libm on many inputs: one f64 per sample, or (x, y) pairs for atan2, pow and hypot. */
  libm(fn: MathsFunction, inputs: Float64Array): Float64Array {
    const input = new Uint8Array(8 + inputs.byteLength);
    new DataView(input.buffer).setUint32(0, MATHS_FUNCTIONS.indexOf(fn), true);
    input.set(bytes(inputs), 8);
    const out = this.#call(this.exports.lp_libm, input);
    if (out.byteLength * ARITY[fn] !== inputs.byteLength) throw new Error(`libm ${fn}: unexpected output size`);
    return new Float64Array(out.buffer, out.byteOffset, out.byteLength / 8);
  }

  /** Starts a job; returns its handle. */
  jobStart(kind: number, params: Uint8Array = new Uint8Array(0)): number {
    const out = this.#call((ptr, len) => this.exports.lp_job_start(kind, ptr, len), params);
    return new DataView(out.buffer, out.byteOffset, out.byteLength).getUint32(0, true);
  }

  /** Runs at most `n` units of a job. */
  jobStep(handle: number, n: number): Step {
    const out = this.#result(() => this.exports.lp_job_step(handle, n >>> 0));
    const v = new DataView(out.buffer, out.byteOffset, out.byteLength);
    return {
      done: v.getUint32(0, true),
      total: v.getUint32(4, true),
      finished: v.getUint32(8, true) === 1,
      part: v.getUint32(12, true),
      payload: out.subarray(16),
    };
  }

  /** Runs the rest of a job and returns its result; the handle is then gone. */
  jobFinish(handle: number): Uint8Array {
    return this.#result(() => this.exports.lp_job_finish(handle));
  }

  /** Cancels a job: true if there was one. */
  jobDrop(handle: number): boolean {
    return this.#guard(() => this.exports.lp_job_drop(handle)) === 1;
  }

  /** How many jobs are alive. */
  jobs(): number {
    return this.#guard(() => this.exports.lp_jobs());
  }

  /** Panics inside the engine, to test what a trap does. */
  testTrap(): never {
    this.#guard(() => this.exports.lp_test_trap());
    throw new Error("lp_test_trap returned");
  }

  /** The last panic's message, if any. Readable after a trap. */
  panicMessage(): string | undefined {
    const ptr = this.exports.lp_panic_message();
    const memory = this.exports.memory.buffer;
    const len = new DataView(memory, ptr, 4).getUint32(0, true);
    return len > 0 ? decoder.decode(new Uint8Array(memory, ptr + 4, len)) : undefined;
  }

  /** Lends `input` to a call and takes its result. */
  #call(fn: (ptr: number, len: number) => number, input: Uint8Array): Uint8Array {
    const len = input.byteLength;
    // `>>> 0`: an export's i32 result reads as signed, and memory may pass 2 GiB.
    const ptr = this.#guard(() => this.exports.lp_alloc(len)) >>> 0;
    // A fresh view: memory may have grown, which detaches older ones.
    new Uint8Array(this.exports.memory.buffer, ptr, len).set(input);
    try {
      return this.#result(() => fn(ptr, len));
    } finally {
      if (!this.#dead) this.exports.lp_free(ptr, len);
    }
  }

  /** Copies a result's payload out, frees the result, and throws a refusal as an EngineError. */
  #result(call: () => number): Uint8Array {
    const block = this.#guard(call) >>> 0;
    const memory = this.exports.memory.buffer;
    const header = new DataView(memory, block, 8);
    const status = header.getUint32(0, true);
    const len = header.getUint32(4, true);
    const payload = new Uint8Array(memory, block + 8, len).slice();
    this.exports.lp_free(block, 8 + len);
    if (status !== 0) throw new EngineError(decoder.decode(payload));
    return payload;
  }

  /** Any exception out of a WebAssembly call is a trap: the instance is dead. */
  #guard<T>(call: () => T): T {
    if (this.#dead) throw new EngineTrap("the engine trapped earlier; this instance is dead");
    try {
      return call();
    } catch (e) {
      this.#dead = true;
      const raw = e instanceof Error ? e.message : String(e);
      // No message: the engine aborted outside a panic (std when memory runs out, or a stack overflow).
      const message = this.panicMessage() ?? `the engine stopped without a panic message (out of memory, or a stack overflow): ${raw}`;
      throw new EngineTrap(message, { cause: e });
    }
  }
}

/** Keeps a live engine: compiles the module once and makes a new instance after a trap. */
export class EngineHost {
  readonly module: WebAssembly.Module;
  #engine: Engine | undefined;
  #starting: Promise<Engine> | undefined;
  /** How many instances trapped. */
  traps = 0;

  constructor(module: WebAssembly.Module) {
    this.module = module;
  }

  static async fromBytes(source: BufferSource): Promise<EngineHost> {
    return EngineHost.#checked(new EngineHost(await WebAssembly.compile(source)));
  }

  static async fromUrl(url: string): Promise<EngineHost> {
    let module: WebAssembly.Module;
    try {
      module = await WebAssembly.compileStreaming(fetch(url));
    } catch {
      // A server that doesn't send application/wasm.
      module = await WebAssembly.compile(await (await fetch(url)).arrayBuffer());
    }
    return EngineHost.#checked(new EngineHost(module));
  }

  static async #checked(host: EngineHost): Promise<EngineHost> {
    if (new Uint8Array(new Uint16Array([1]).buffer)[0] !== 1) throw new Error("the engine needs a little-endian machine");
    const { abi } = (await host.engine()).version();
    if (abi !== ABI) throw new Error(`the engine speaks ABI ${abi}; this app speaks ${ABI}`);
    return host;
  }

  /** The live instance, replacing a dead one. Callers that ask at once share one new instance. */
  engine(): Promise<Engine> {
    if (this.#engine && !this.#engine.dead) return Promise.resolve(this.#engine);
    this.#starting ??= (async () => {
      // Counted when noticed, once, even if the new instance fails to start.
      if (this.#engine) {
        this.traps++;
        this.#engine = undefined;
      }
      try {
        return (this.#engine = new Engine(await WebAssembly.instantiate(this.module, {})));
      } finally {
        this.#starting = undefined;
      }
    })();
    return this.#starting;
  }
}

function bytes(a: ArrayBufferView): Uint8Array {
  return new Uint8Array(a.buffer, a.byteOffset, a.byteLength);
}
