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
  lp_budget(ptr: number, len: number): number;
  lp_ink(ptr: number, len: number): number;
  lp_caption(ptr: number, len: number): number;
  lp_generator(ptr: number, len: number): number;
  lp_job_start(kind: number, ptr: number, len: number): number;
  lp_job_step(handle: number, n: number): number;
  lp_job_finish(handle: number): number;
  lp_job_drop(handle: number): number;
  lp_job_part_name(kind: number, part: number): number;
  lp_jobs(): number;
  lp_panic_message(): number;
  lp_test_trap(): void;
}

/** The ABI version this file speaks. */
export const ABI = 3;

/** Job kinds. */
export const JOB_GOLDEN = 1;
export const JOB_COMPOSE = 2;
export const JOB_GENERATOR = 3;

/**
 * A generator job's parts are numbered `family index × GENERATOR_PART_STRIDE + the family's own part`,
 * so `jobPartName(JOB_GENERATOR, part)` names a part without being told the family.
 */
export const GENERATOR_PART_STRIDE = 2 ** 16;

/** The generator families, in the engine's order (`Family::ALL`): a family crosses as its index. */
export const FAMILIES = ["chladni"] as const;
export type Family = (typeof FAMILIES)[number];

/** Where a generator's parameters come from: the family's defaults, its `vary(seed)`, or values in its `params` order. */
export type GeneratorSource = { from: "defaults" } | { from: "seed"; seed: number } | { from: "values"; values: readonly number[] };

/** A family's parameter: its name and the range the engine holds it to. */
export interface GeneratorParam {
  name: string;
  min: number;
  max: number;
  /** A whole number (every parameter so far). */
  whole: boolean;
}

/** A family and one generator of it, as `lp_generator` describes them. */
export interface GeneratorInfo {
  family: Family;
  index: number;
  /** The family's parameters, in the order a generator's values take them. */
  params: GeneratorParam[];
  /** The generator's values, by parameter name, in `params` order. */
  values: Record<string, number>;
  /** The seed `vary` drew the values from, or null. */
  seed: number | null;
  /** What the caption says of it, in ASCII; the caller adds the seed and the date. */
  label: string;
}

/** A rectangle in micrometres: `x0 ≤ x ≤ x1`, `y0 ≤ y ≤ y1`, y down. */
export interface Rect {
  x0: number;
  y0: number;
  x1: number;
  y1: number;
}

/**
 * The A3 profile's rectangles (crates/engine/src/profile.rs, `Profile::a3`), which the compose job,
 * the budget, the ink preview and captions use until the frame serves its own profile: the sheet the
 * pen reaches, the picture 8 mm inside it, and the caption's box below the picture. The tests hold
 * them to the engine's.
 */
export const A3 = {
  area: { x0: 0, y0: 0, x1: 420_000, y1: 297_000 },
  picture: { x0: 8_000, y0: 8_000, x1: 412_000, y1: 289_000 },
  caption: { x0: 8_000, y0: 290_000, x1: 412_000, y1: 295_000 },
} as const satisfies Record<string, Rect>;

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

/** A drawing's budget (the engine's `plan::Budget`), for the A3 profile. */
export interface Budget {
  /** Everything: drawing, travel and pen events. */
  seconds: number;
  minutes: number;
  draw_s: number;
  travel_s: number;
  pen_s: number;
  /** Line length. */
  draw_mm: number;
  travel_mm: number;
  /** Pen lifts: one per path. */
  lifts: number;
  segments: number;
  /** The fullest 5 mm cell's ink, as a share of its pen's cap: 1 is full. */
  fullest_cell: number;
  /** Cells over their cap: none in a composed picture. */
  cells_over: number;
}

/** An ink preview: sRGB, 8 bits a channel, rows top to bottom. */
export interface InkPreview {
  width: number;
  height: number;
  rgba: Uint8ClampedArray;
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

  /** The budget of a picture (paths.bin) in the A3 profile: drawing time, line length, pen lifts. */
  budget(paths: Uint8Array): Budget {
    return JSON.parse(decoder.decode(this.#call(this.exports.lp_budget, paths)));
  }

  /** The ink preview of a picture (paths.bin) over the A3 area, at 1 to 4 pixels a millimetre (`pxPerMm`). */
  ink(paths: Uint8Array, pxPerMm: number): InkPreview {
    // The engine refuses what's out of range; a fraction or a number past
    // a u32 would otherwise reach it cut or wrapped.
    if (!Number.isInteger(pxPerMm) || pxPerMm < 0 || pxPerMm > 0xffff_ffff) {
      throw new RangeError(`the ink preview takes whole pixels per mm; got ${pxPerMm}`);
    }
    const input = new Uint8Array(4 + paths.byteLength);
    new DataView(input.buffer).setUint32(0, pxPerMm >>> 0, true);
    input.set(paths, 4);
    const out = this.#call(this.exports.lp_ink, input);
    const v = new DataView(out.buffer, out.byteOffset, out.byteLength);
    const width = v.getUint32(0, true);
    const height = v.getUint32(4, true);
    if (out.byteLength !== 8 + 4 * width * height) throw new Error("ink: unexpected output size");
    return { width, height, rgba: new Uint8ClampedArray(out.buffer, out.byteOffset + 8, 4 * width * height) };
  }

  /** A caption's strokes (paths.bin), set in the A3 profile's caption box. */
  caption(text: string): Uint8Array {
    return this.#call(this.exports.lp_caption, new TextEncoder().encode(text));
  }

  /**
   * A family and one generator of it: the family's parameters and their ranges, the generator's
   * values and label. Refuses (an EngineError) values the family's check refuses, saying why.
   */
  generator(family: Family | number, source: GeneratorSource): GeneratorInfo {
    return JSON.parse(decoder.decode(this.#call(this.exports.lp_generator, generatorInput(family, source))));
  }

  /** Starts a job; returns its handle. */
  jobStart(kind: number, params: Uint8Array = new Uint8Array(0)): number {
    const out = this.#call((ptr, len) => this.exports.lp_job_start(kind, ptr, len), params);
    return new DataView(out.buffer, out.byteOffset, out.byteLength).getUint32(0, true);
  }

  /**
   * Runs at most `n` units of a job, but for the compose job, which prepares a path whole: a step
   * that starts on a path of more than `n` points does all of them.
   */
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

  /**
   * Runs the rest of a job and returns its result; the handle is then gone. The compose job refuses
   * a result past the ABI's result limits (an EngineError), and its handle is gone then too.
   */
  jobFinish(handle: number): Uint8Array {
    return this.#result(() => this.exports.lp_job_finish(handle));
  }

  /** The name of a part of a job of `kind`, as `jobStep` numbers them. */
  jobPartName(kind: number, part: number): string {
    return decoder.decode(this.#result(() => this.exports.lp_job_part_name(kind >>> 0, part >>> 0)));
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

/** A generator in the ABI's form: `[family: u32][source: u32]`, then nothing, `[seed: u32]` or an f64 per parameter. */
export function generatorInput(family: Family | number, source: GeneratorSource): Uint8Array {
  const index = typeof family === "number" ? family : FAMILIES.indexOf(family);
  if (!isU32(index)) throw new RangeError(`no generator family ${family}`);
  const rest = source.from === "defaults" ? 0 : source.from === "seed" ? 4 : 8 * source.values.length;
  const input = new Uint8Array(8 + rest);
  const v = new DataView(input.buffer);
  v.setUint32(0, index, true);
  v.setUint32(4, { defaults: 0, seed: 1, values: 2 }[source.from], true);
  if (source.from === "seed") {
    // A fraction or a number past a u32 would otherwise reach the engine cut or wrapped.
    if (!isU32(source.seed)) throw new RangeError(`a seed is a whole number from 0 to 2^32 − 1; got ${source.seed}`);
    v.setUint32(8, source.seed, true);
  } else if (source.from === "values") {
    source.values.forEach((x, i) => v.setFloat64(8 + 8 * i, x, true));
  }
  return input;
}

/** The generator job's parameters: the area in µm, then the generator. */
export function generatorJobParams(area: Rect, family: Family | number, source: GeneratorSource): Uint8Array {
  const corners = [area.x0, area.y0, area.x1, area.y1];
  if (!corners.every((c) => Number.isInteger(c) && c >= -(2 ** 31) && c < 2 ** 31)) {
    throw new RangeError(`an area's corners are whole micrometres within an i32; got ${corners.join(", ")}`);
  }
  const generator = generatorInput(family, source);
  const input = new Uint8Array(16 + generator.byteLength);
  const v = new DataView(input.buffer);
  corners.forEach((c, i) => v.setInt32(4 * i, c, true));
  input.set(generator, 16);
  return input;
}

const isU32 = (x: number) => Number.isInteger(x) && x >= 0 && x <= 0xffff_ffff;

/** The compose job's parameters: a picture's paths.bin, and a caption's, if any. */
export function composeParams(picture: Uint8Array, caption?: Uint8Array): Uint8Array {
  const input = new Uint8Array(4 + picture.byteLength + (caption?.byteLength ?? 0));
  new DataView(input.buffer).setUint32(0, picture.byteLength, true);
  input.set(picture, 4);
  if (caption) input.set(caption, 4 + picture.byteLength);
  return input;
}

function bytes(a: ArrayBufferView): Uint8Array {
  return new Uint8Array(a.buffer, a.byteOffset, a.byteLength);
}
