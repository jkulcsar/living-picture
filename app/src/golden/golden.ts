// The golden test through WebAssembly (PLAN.md §3). The same checks run in
// Node (V8, through vitest) and in the app's worker (Safari on the phone).
// Their native twins are the engine's own tests and `lp golden`.

import golden from "../../../crates/engine/golden.json";
import { ABI, EngineError, EngineTrap, JOB_GOLDEN, type Engine, type EngineHost } from "../engine/engine.ts";
import { runJob, type StepReport } from "../engine/jobs.ts";
import { rng } from "./mulberry32.ts";

export interface Check {
  name: string;
  ok: boolean;
  detail: string;
  ms?: number;
}

export interface GoldenReport {
  ok: boolean;
  engine: string;
  checks: Check[];
  /** The fingerprint as this build computed it. */
  fingerprint: unknown;
  /** Where it differs from golden.json. */
  differences: string[];
  /** Milliseconds: each part of the fingerprint (from the run in steps of 1,000), and each run. */
  ms: Record<string, number>;
  /** Set by the worker: the files it runs from (its script, the engine), so the server can tell a stale page. */
  assets?: string[];
}

export interface GoldenOptions {
  onCheck?(check: Check): void;
  signal?: AbortSignal;
}

/** A fixed step size. Every step lies within one part of the fingerprint: a step ends where a part begins. */
const STEP = 1_000;

const decoder = new TextDecoder();
const now = () => performance.now();

/**
 * A golden job's parameters: `[mulberry32 count][samples]`, then `[walks]` for a test picture,
 * then `[pictures per generator family]` (the defaults, then `vary(seed)` for each golden seed).
 */
export function goldenSizes(mulberry32: number, samples: number, walks?: number, generators?: number): Uint8Array {
  const sizes = [mulberry32, samples];
  if (walks !== undefined || generators !== undefined) sizes.push(walks ?? 0);
  if (generators !== undefined) sizes.push(generators);
  return new Uint8Array(new Uint32Array(sizes).buffer);
}

/** Where two JSON values differ, as "path: expected …, got …" lines. */
export function diff(expected: unknown, got: unknown, path = "fingerprint", out: string[] = []): string[] {
  const isObject = (v: unknown): v is Record<string, unknown> => typeof v === "object" && v !== null && !Array.isArray(v);
  if (isObject(expected) && isObject(got)) {
    for (const key of new Set([...Object.keys(expected), ...Object.keys(got)])) {
      diff(expected[key], got[key], `${path}.${key}`, out);
    }
  } else if (Array.isArray(expected) && Array.isArray(got) && expected.length === got.length) {
    expected.forEach((x, i) => diff(x, got[i], `${path}[${i}]`, out));
  } else if (JSON.stringify(expected) !== JSON.stringify(got)) {
    out.push(`${path}: expected ${JSON.stringify(expected)}, got ${JSON.stringify(got)}`);
  }
  return out;
}

function sameBytes(a: ArrayBufferView, b: ArrayBufferView): boolean {
  if (a.byteLength !== b.byteLength) return false;
  const x = new Uint8Array(a.buffer, a.byteOffset, a.byteLength);
  const y = new Uint8Array(b.buffer, b.byteOffset, b.byteLength);
  for (let i = 0; i < x.length; i++) if (x[i] !== y[i]) return false;
  return true;
}

/** Runs every check; never throws for a failed check, only reports it. */
export async function runGolden(host: EngineHost, options: GoldenOptions = {}): Promise<GoldenReport> {
  const checks: Check[] = [];
  const ms: Record<string, number> = {};
  const add = (check: Check) => {
    checks.push(check);
    options.onCheck?.(check);
  };
  const attempt = async (name: string, f: () => Promise<Check> | Check) => {
    try {
      add(await f());
    } catch (e) {
      options.signal?.throwIfAborted();
      add({ name, ok: false, detail: `threw ${e instanceof Error ? `${e.name}: ${e.message}` : String(e)}` });
    }
  };

  const engine = await host.engine();
  let versions = { engine: "?", abi: 0 };
  await attempt("versions", () => {
    versions = engine.version();
    const ok = versions.engine === golden.engine && versions.abi === ABI;
    return { name: "versions", ok, detail: `engine ${versions.engine} (golden.json: ${golden.engine}), ABI ${versions.abi}` };
  });

  await attempt("mulberry32 = the prototype's rng", () => mulberry32Check(engine));
  await attempt("refusals", () => refusalCheck(engine));
  await attempt("large buffers in and out", () => bufferCheck(engine));

  // The fingerprint: in one go, in steps of 1,000, and in steps sized to 40 ms.
  let fingerprint: unknown;
  let differences: string[] = ["not computed"];
  await attempt("fingerprint in one go", () => {
    const t0 = now();
    const json = decoder.decode(engine.jobFinish(engine.jobStart(JOB_GOLDEN)));
    ms.once = now() - t0;
    fingerprint = JSON.parse(json);
    differences = diff(golden.fingerprint, fingerprint);
    const ok = differences.length === 0;
    return { name: "fingerprint in one go", ok, ms: ms.once, detail: ok ? "matches golden.json" : differences.join("; ") };
  });
  // The engine names the parts (mulberry32, the maths functions, the test
  // picture's stages, then the generators'; order's come round once per pen,
  // and a generator's stages once per picture).
  const partName = (part: number) => engine.jobPartName(JOB_GOLDEN, part);
  for (const sized of [false, true]) {
    const name = sized ? "fingerprint in steps of about 40 ms" : `fingerprint in steps of ${STEP}`;
    await attempt(name, async () => {
      const steps: StepReport[] = [];
      const t0 = now();
      const out = await runJob(engine, JOB_GOLDEN, undefined, {
        signal: options.signal,
        step: sized ? undefined : STEP,
        onStep: (s) => steps.push(s),
      });
      const total = now() - t0;
      ms[sized ? "steps of about 40 ms" : `steps of ${STEP}`] = total;
      const got = JSON.parse(decoder.decode(out));
      const d = diff(golden.fingerprint, got);
      let detail = d.length === 0 ? "matches golden.json" : d.join("; ");
      if (sized) {
        const ns = steps.map((s) => s.n);
        detail += `; ${steps.length} steps of ${Math.min(...ns)}–${Math.max(...ns)} units`;
      } else {
        // Each step lies within one part, the one the step before reported.
        let part = 0;
        for (const s of steps) {
          const name = partName(part);
          ms[name] = (ms[name] ?? 0) + s.ms;
          part = s.part;
        }
      }
      return { name, ok: d.length === 0, ms: total, detail };
    });
  }

  await attempt("cancel", () => cancelCheck(engine, options.signal));
  // Before the trap, which takes every job with the instance.
  await attempt("no jobs left", () => {
    const left = engine.jobs();
    return { name: "no jobs left", ok: left === 0, detail: `${left} jobs alive` };
  });
  await attempt("a trap, and a new instance", () => trapCheck(host, engine));

  return {
    ok: checks.every((c) => c.ok),
    engine: versions.engine,
    checks,
    fingerprint,
    differences,
    ms,
  };
}

/** The buffer call: the engine's mulberry32 against the prototype's, value by value. */
function mulberry32Check(engine: Engine): Check {
  const count = 10_000;
  let mismatches = 0;
  const t0 = now();
  for (const seed of golden.fingerprint.mulberry32.seeds) {
    const out = engine.mulberry32(seed, count);
    if (out.length !== count) return { name: "mulberry32 = the prototype's rng", ok: false, detail: `${out.length} values for ${count}` };
    const r = rng(seed);
    for (let i = 0; i < count; i++) if (out[i] / 4294967296 !== r()) mismatches++;
  }
  const seeds = golden.fingerprint.mulberry32.seeds.length;
  return {
    name: "mulberry32 = the prototype's rng",
    ok: mismatches === 0,
    ms: now() - t0,
    detail: `${seeds} seeds × ${count} values, ${mismatches} differ`,
  };
}

/** Refusals come back as errors and leave the instance alive. */
function refusalCheck(engine: Engine): Check {
  const refused = (f: () => unknown, expect: RegExp) => {
    try {
      f();
      return `no refusal (expected ${expect})`;
    } catch (e) {
      return e instanceof EngineError && expect.test(e.message) ? "" : `${e}`;
    }
  };
  const problems = [
    refused(() => engine.mulberry32(1, 2 ** 24 + 1), /at most/),
    refused(() => engine.libm("hypot", new Float64Array(3)), /16 bytes a sample/),
    refused(() => engine.jobStep(0xfffffff0, 1), /no job/),
    refused(() => engine.jobStart(99), /no job kind 99/),
    refused(() => engine.jobStart(JOB_GOLDEN, goldenSizes(50_000_001, 0)), /sizes up to/),
    refused(() => engine.jobStart(JOB_GOLDEN, goldenSizes(1, 1, 20_001)), /walks/),
    refused(() => engine.jobStart(JOB_GOLDEN, goldenSizes(1, 1, 0, 4)), /generator pictures a family/),
  ].filter(Boolean);
  const alive = !engine.dead && engine.version().abi === ABI;
  return {
    name: "refusals",
    ok: problems.length === 0 && alive,
    detail: problems.length ? problems.join("; ") : "seven bad calls refused; the instance still answers",
  };
}

/** 16 MB in and 16 MB out in one call; the same bits in four calls; no memory kept. */
function bufferCheck(engine: Engine): Check {
  const n = 2_000_000;
  const r = rng(7);
  const xs = new Float64Array(n);
  for (let i = 0; i < n; i++) xs[i] = (r() - 0.5) * 1e4;
  const t0 = now();
  const whole = engine.libm("sin", xs);
  const ms = now() - t0;
  let same = whole.length === n;
  for (let k = 0; k < 4 && same; k++) {
    const a = (k * n) / 4;
    const b = ((k + 1) * n) / 4;
    same = sameBytes(engine.libm("sin", xs.subarray(a, b)), whole.subarray(a, b));
  }
  // Blocks are freed: repeating the call needs no more memory.
  const before = engine.exports.memory.buffer.byteLength;
  for (let i = 0; i < 3; i++) engine.libm("sin", xs);
  const after = engine.exports.memory.buffer.byteLength;
  const mb = (b: number) => `${(b / 2 ** 20).toFixed(0)} MB`;
  return {
    name: "large buffers in and out",
    ok: same && after === before,
    ms,
    detail: `sin of 2,000,000 values (16 MB each way) in one call and in four: ${same ? "same bits" : "DIFFERENT"}; memory ${mb(before)} → ${mb(after)} after three more`,
  };
}

/**
 * A long job cancelled mid-run, from a timer as a message would: it stops
 * within a step or two and is dropped. The latency counts from when the
 * timer was due, not from its callback, which runs only between steps.
 */
async function cancelCheck(engine: Engine, outer?: AbortSignal): Promise<Check> {
  const controller = new AbortController();
  outer?.addEventListener("abort", () => controller.abort(outer.reason), { once: true });
  let steps = 0;
  const due = now() + 150;
  const timer = setTimeout(() => controller.abort(), 150);
  try {
    // 750 million units: seconds of work anywhere.
    await runJob(engine, JOB_GOLDEN, goldenSizes(50_000_000, 50_000_000), { signal: controller.signal, onStep: () => steps++ });
    return { name: "cancel", ok: false, detail: "the job finished instead" };
  } catch (e) {
    outer?.throwIfAborted();
    const latency = now() - due;
    const aborted = e instanceof Error && e.name === "AbortError";
    const left = engine.jobs();
    // The engine goes on as before.
    const small = JSON.parse(decoder.decode(engine.jobFinish(engine.jobStart(JOB_GOLDEN, goldenSizes(10, 10)))));
    const ok = aborted && left === 0 && latency < 250 && small.mulberry32.count === 10;
    return {
      name: "cancel",
      ok,
      ms: latency,
      detail: `${aborted ? "aborted" : `threw ${e}`} after ${steps} steps, ${latency.toFixed(1)} ms after the cancel was due; ${left} jobs left; a new job runs`,
    };
  } finally {
    clearTimeout(timer);
  }
}

/** A panic traps; the instance is dead; the host makes a new one with no jobs. */
async function trapCheck(host: EngineHost, engine: Engine): Promise<Check> {
  const name = "a trap, and a new instance";
  engine.jobStart(JOB_GOLDEN, goldenSizes(10, 10)); // alive at the trap, gone with the instance
  try {
    engine.testTrap();
  } catch (e) {
    const trapped = e instanceof EngineTrap && /a panic on purpose/.test(e.message);
    let deadRefuses = false;
    try {
      engine.version();
    } catch (e2) {
      deadRefuses = e2 instanceof EngineTrap;
    }
    const fresh = await host.engine();
    const ok = trapped && engine.dead && deadRefuses && fresh !== engine && fresh.version().abi === ABI && fresh.jobs() === 0;
    const message = e instanceof Error ? e.message.split("\n").pop() : String(e);
    return { name, ok, detail: `trapped with "${message}"; the old instance refuses; a new one answers, with no jobs` };
  }
  return { name, ok: false, detail: "no trap" };
}
