// engine-wasm's ABI from JavaScript, in V8: buffers in and out, refusals,
// memory growth, freeing, jobs and traps.

import { readFileSync } from "node:fs";
import { beforeAll, describe, expect, it, vi } from "vitest";
import golden from "../../../crates/engine/golden.json";
import { rng } from "../golden/mulberry32.ts";
import { ABI, EngineError, EngineHost, EngineTrap, JOB_GOLDEN, type Engine } from "./engine.ts";

const decoder = new TextDecoder();
const sizes = (m: number, s: number) => new Uint8Array(new Uint32Array([m, s]).buffer);

let host: EngineHost;
let engine: Engine;

beforeAll(async () => {
  host = await EngineHost.fromBytes(readFileSync(new URL("./engine.wasm", import.meta.url)));
  engine = await host.engine();
});

describe("the WebAssembly engine", () => {
  it("declares no SIMD, relaxed or not (PLAN.md §3)", () => {
    // The linker lists the features the module uses in a custom section: [count] then [prefix][name]…
    const [section] = WebAssembly.Module.customSections(host.module, "target_features");
    const b = new Uint8Array(section);
    let i = 0;
    const leb = () => {
      let r = 0;
      for (let shift = 0; ; shift += 7) {
        const x = b[i++];
        r |= (x & 127) << shift;
        if (!(x & 128)) return r;
      }
    };
    const features: string[] = [];
    for (let n = leb(); n > 0; n--) {
      const prefix = String.fromCharCode(b[i++]);
      const len = leb();
      features.push(prefix + new TextDecoder().decode(b.subarray(i, i + len)));
      i += len;
    }
    expect(features).toContain("+mutable-globals"); // the section was read
    expect(features.filter((f) => f.includes("simd"))).toEqual([]);
  });

  it("reports its versions", () => {
    expect(engine.version()).toEqual({ engine: golden.engine, abi: ABI });
  });

  it("passes buffers in and out: mulberry32 is the prototype's", () => {
    for (const seed of [0, 1, 42, 0xffffffff]) {
      const out = engine.mulberry32(seed, 1000);
      const r = rng(seed);
      expect(Array.from(out, (x) => x / 4294967296)).toEqual(Array.from({ length: 1000 }, r));
    }
    expect(engine.mulberry32(5, 0)).toHaveLength(0);
  });

  it("passes floats in and out: libm", () => {
    expect(Array.from(engine.libm("pow", new Float64Array([2, 10, 9, 0.5, -1, Infinity])))).toEqual([1024, 3, 1]);
    expect(Array.from(engine.libm("sin", new Float64Array([0, -0])), (x) => Object.is(x, -0))).toEqual([false, true]);
    expect(engine.libm("exp", new Float64Array(0))).toHaveLength(0);
  });

  it("refuses bad input with an error and stays alive", () => {
    expect(() => engine.mulberry32(1, 2 ** 24 + 1)).toThrow(EngineError);
    expect(() => engine.libm("atan2", new Float64Array(5))).toThrow(/16 bytes a sample/);
    expect(() => engine.jobStep(123456789, 1)).toThrow(/no job 123456789/);
    expect(() => engine.jobFinish(123456789)).toThrow(EngineError);
    expect(() => engine.jobStart(42)).toThrow(/no job kind 42/);
    expect(() => engine.jobStart(JOB_GOLDEN, new Uint8Array(3))).toThrow(/0, 8, 12 or 16 bytes/);
    expect(engine.dead).toBe(false);
    expect(engine.version().abi).toBe(ABI);
  });

  it("survives memory growth during a call", () => {
    const before = engine.exports.memory.buffer;
    const n = 4_000_000; // 32 MB in, 32 MB out: more than the memory holds yet
    const out = engine.libm("cos", new Float64Array(n));
    expect(engine.exports.memory.buffer).not.toBe(before); // it grew, detaching old views
    expect(out).toHaveLength(n);
    expect(out[0]).toBe(1);
    expect(out[n - 1]).toBe(1);
  });

  it("frees what it allocates", async () => {
    // A fresh instance: one that grew earlier would hide a leak in its free memory.
    const engine = await new EngineHost(host.module).engine();
    for (let i = 0; i < 5; i++) engine.mulberry32(i, 500_000);
    const settled = engine.exports.memory.buffer.byteLength;
    for (let i = 0; i < 200; i++) {
      engine.mulberry32(i, 500_000);
      engine.libm("sin", new Float64Array(10_000));
      engine.version();
    }
    expect(engine.exports.memory.buffer.byteLength).toBe(settled);
  });

  it("steps, finishes and drops jobs", () => {
    const h = engine.jobStart(JOB_GOLDEN, sizes(100, 300));
    expect(engine.jobStep(h, 0)).toMatchObject({ done: 0, total: 8 * 100 + 7 * 300, finished: false });
    // A step ends where a part begins: mulberry32's 800 units, then each function's 300.
    const s = engine.jobStep(h, 1000);
    expect(s).toMatchObject({ done: 800, finished: false });
    expect(s.payload).toHaveLength(0);
    expect(engine.jobStep(h, 1000)).toMatchObject({ done: 1100, finished: false });
    const fingerprint = JSON.parse(decoder.decode(engine.jobFinish(h)));
    expect(fingerprint.mulberry32.count).toBe(100);
    expect(() => engine.jobStep(h, 1)).toThrow(/no job/);

    const d = engine.jobStart(JOB_GOLDEN);
    expect(engine.jobs()).toBe(1);
    expect(engine.jobDrop(d)).toBe(true);
    expect(engine.jobDrop(d)).toBe(false);
    expect(engine.jobs()).toBe(0);
  });

  it("dies on a trap, and the host makes a new instance", async () => {
    // A host of its own, so a trap here doesn't touch the shared one.
    const h = new EngineHost(host.module);
    const e = await h.engine();
    e.jobStart(JOB_GOLDEN);
    expect(() => e.testTrap()).toThrow(EngineTrap);
    expect(e.dead).toBe(true);
    expect(e.panicMessage()).toMatch(/lp_test_trap: a panic on purpose/);
    expect(() => e.version()).toThrow(/dead/);
    const fresh = await h.engine();
    expect(fresh).not.toBe(e);
    expect(h.traps).toBe(1);
    expect(fresh.version().abi).toBe(ABI);
    expect(fresh.jobs()).toBe(0);
    expect(fresh.panicMessage()).toBeUndefined();
  });

  it("gives callers that ask at once one new instance", async () => {
    const h = new EngineHost(host.module);
    const [a, b] = await Promise.all([h.engine(), h.engine()]);
    expect(a).toBe(b);
    expect(() => a.testTrap()).toThrow(EngineTrap);
    const [c, d] = await Promise.all([h.engine(), h.engine()]);
    expect(c).toBe(d);
    expect(c).not.toBe(a);
    expect(h.traps).toBe(1);
  });

  it("counts a trap once when the new instance fails to start", async () => {
    const h = new EngineHost(host.module);
    await h.engine().then((e) => expect(() => e.testTrap()).toThrow(EngineTrap));
    vi.spyOn(WebAssembly, "instantiate").mockRejectedValueOnce(new Error("no memory for an instance"));
    await expect(h.engine()).rejects.toThrow(/no memory/);
    expect((await h.engine()).dead).toBe(false);
    expect(h.traps).toBe(1);
  });

  it("works with memory past 2 GiB, and says so when memory runs out", async () => {
    const e = await new EngineHost(host.module).engine();
    // A block of almost 2 GiB: what comes after it lies above 2³¹, where an i32 reads negative.
    e.exports.lp_alloc(0x7ff0_0000);
    const [a, b] = [e.mulberry32(9, 2_000_000), engine.mulberry32(9, 2_000_000)];
    expect(Buffer.from(a.buffer, a.byteOffset, a.byteLength).equals(Buffer.from(b.buffer, b.byteOffset, b.byteLength))).toBe(true);
    expect(e.exports.memory.buffer.byteLength).toBeGreaterThan(2 ** 31);
    expect(e.libm("cos", new Float64Array([0]))[0]).toBe(1);
    // Another one doesn't fit in 4 GiB: a trap that says why.
    expect(() => e.exports.lp_alloc(0x7fff_fff0)).toThrow();
    expect(e.panicMessage()).toMatch(/out of memory: no block of 2147483632 bytes/);
    // Inside the engine std aborts without a panic: the trap says what that means.
    const f = await new EngineHost(host.module).engine();
    f.exports.lp_alloc(0x7ff0_0000);
    f.exports.lp_alloc(0x7f00_0000);
    expect(() => f.mulberry32(1, 2 ** 24)).toThrow(/without a panic message/);
    expect(f.dead).toBe(true);
  });
});
