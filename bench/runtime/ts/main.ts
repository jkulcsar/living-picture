// node bench.mjs <task> [args]: runs one task and prints one JSON line.
// Compute tasks run three times in this process and report the first run
// (cold, as on a fresh start) and the best (warm, as in a long-running service).
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { makeDrawing } from "./common.ts";
import { encodePlan } from "./encode.ts";
import { planDrawing } from "./plan.ts";
import { flow, foldJournal, serve, stream } from "./tasks.ts";

const RUNS = 3;
const [task, ...args] = process.argv.slice(2);
const num = (i: number, fallback: number) => (args[i] !== undefined ? Number(args[i]) : fallback);
const now = () => performance.now();

/** Peak resident memory from the kernel (Linux), in kB. */
function hwmKb(): number | null {
  if (!existsSync("/proc/self/status")) return null;
  const m = /VmHWM:\s+(\d+)/.exec(readFileSync("/proc/self/status", "utf8"));
  return m ? Number(m[1]) : null;
}

const out = (ms: Record<string, number>, check: unknown) =>
  console.log(JSON.stringify({ lang: "ts", task, ms, check, hwm_kb: hwmKb(), v8: process.versions.v8 }));

/** Run `f` RUNS times; return the first and best times and the last result. */
function rep<T>(f: () => T): { first: number; best: number; result: T } {
  let first = 0;
  let best = Infinity;
  let result!: T;
  for (let i = 0; i < RUNS; i++) {
    const t0 = now();
    result = f();
    const ms = now() - t0;
    if (i === 0) first = ms;
    best = Math.min(best, ms);
  }
  return { first, best, result };
}

switch (task) {
  case "plan": {
    const d = makeDrawing(num(0, 200), num(1, 300));
    const r = rep(() => planDrawing(d));
    out({ first: r.first, best: r.best }, { segments: r.result.n, totalTime: r.result.totalTime, sumVp: r.result.sumVp });
    break;
  }
  case "encode": {
    const d = makeDrawing(num(0, 200), num(1, 300));
    const p = planDrawing(d);
    const r = rep(() => encodePlan(p));
    const e = r.result;
    if (args[2]) writeFileSync(args[2], e.bytes.subarray(0, e.length));
    out({ first: r.first, best: r.best }, { records: e.records, sumDt: e.sumDt, fnv: e.fnv, totalTime: p.totalTime });
    break;
  }
  case "journal": {
    const r = rep(() => foldJournal(args[0]));
    out({ first: r.first, best: r.best }, r.result);
    break;
  }
  case "flow": {
    const r = rep(() => flow(num(0, 1000), num(1, 200)));
    out({ first: r.first, best: r.best }, r.result);
    break;
  }
  case "serve":
    serve(num(0, 8790));
    break;
  case "stream": {
    const t0 = now();
    const r = await stream(args[0], args[1], num(2, 100000));
    out({ stream: now() - t0, connect: r.connectMs, play: r.playMs, playCpu: r.playCpuMs,
      steady: r.steadyMs, steadyCpu: r.steadyCpuMs }, r.result);
    break;
  }
  default:
    console.error("tasks: plan, encode, journal, flow, serve, stream");
    process.exit(2);
}
