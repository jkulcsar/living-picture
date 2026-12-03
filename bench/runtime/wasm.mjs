// node wasm.mjs <lp_bench.wasm>: times the WebAssembly build of the Rust library
// (plan, encode, flow with platform maths and with libm) and prints one JSON line.
import { readFileSync } from "node:fs";

const { instance } = await WebAssembly.instantiate(readFileSync(process.argv[2]), {});
const e = instance.exports;
const median = (xs) => xs.slice().sort((a, b) => a - b)[Math.floor(xs.length / 2)];
const time = (f, runs = 3) => {
  const ms = [];
  let r;
  for (let i = 0; i < runs; i++) {
    const t0 = performance.now();
    r = f();
    ms.push(performance.now() - t0);
  }
  return { ms: median(ms), r };
};
const plan = time(() => e.plan_total_time(200, 300));
const encode = time(() => e.encode_fnv(200, 300));
const flowStd = time(() => e.flow_std_sum_x(1000, 200));
const flowLibm = time(() => e.flow_libm_sum_x(1000, 200));
console.log(JSON.stringify({
  lang: "wasm",
  ms: { plan: plan.ms, encode: encode.ms, flowStd: flowStd.ms, flowLibm: flowLibm.ms },
  check: { totalTime: plan.r, fnv: encode.r >>> 0, records: e.encode_records(), flowStdSumX: flowStd.r, flowLibmSumX: flowLibm.r },
}));
