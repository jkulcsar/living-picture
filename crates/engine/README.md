# The engine

The picture engine of [`PLAN.md`](../../PLAN.md) §3: one Rust crate,
compiled to WebAssembly for the browser (through
[`engine-wasm`](../engine-wasm/src/lib.rs)) and natively for the Pi and the
Mac (through [`lp`](../lp/src/main.rs), later the frame service). What the
browser previews is what the Pi draws, because both run the same code and
get the same bits.

So far it holds the foundations of S1: mulberry32, FNV-1a, resumable jobs
and the golden fingerprint. Paths, the composer, order, the planner and the
generators follow (S1 items 3–4).

## Same bits everywhere, and what enforces it

| Rule (PLAN.md §3) | Enforced by |
|---|---|
| No I/O, no clock, no threads | the crate is `no_std` with `alloc`: none of them exist there |
| Maths through `libm`, never std's `sin`, `exp`, `powf`… | they don't exist in `no_std` either; elsewhere in the workspace, clippy's `disallowed-methods` ([`clippy.toml`](../../clippy.toml)) refuses them (checked by planting `x.sin()`, `x.powi(2)` and `f64::exp(x)`) |
| No float operation whose result is the target's choice | `core` has some, so `no_std` doesn't keep them out: clippy refuses `algebraic_add` and its kin (the compiler may fuse them: the Mac's release build differed from its debug build and from wasm32) and float `max`/`min` (on +0.0 and −0.0 the Mac returns one, wasm32 and ARMv6 the other; `libm::fmaximum_num` orders them) |
| No result that depends on an order the machine picks | no `HashMap` in `no_std`, elsewhere `disallowed-types`; and no unstable sort, whose order of equal elements depends on the element's size (660 of 1,990 sorts of `(u32, usize)` differed between the Mac and wasm32) |
| mulberry32 for random numbers | [`rand.rs`](src/rand.rs), tested against the prototype's `rng` in Rust and in JavaScript |
| One `libm` | pinned exactly (`=0.2.16`) in the workspace's `Cargo.toml`; on the engine's targets its per-architecture code covers only correctly rounded operations (aarch64: fma, rint, sqrt; wasm32 and ARMv6: none with the default features), which give the same bits on every machine. (32-bit x86 without SSE would use the x87 for `exp`; it isn't a target.) |
| No relaxed SIMD | nothing enables it: the build sets no target features and the engine uses no `core::arch`; a test reads the WebAssembly module's declared features and refuses any SIMD (`engine.test.ts`) |
| Every build agrees | the golden test, below, on four targets |

## The golden test

[`golden.rs`](src/golden.rs) computes a fingerprint, and
[`golden.json`](golden.json) holds the expected one with the engine version
it belongs to:

1. **mulberry32:** one FNV-1a hash over the first 100,000 outputs of each of
   8 seeds (0, 1, 2, 42, 1234, 2³¹ − 1, 2³¹, 2³² − 1).
2. **The maths probe:** for each of `sin`, `cos`, `exp`, `ln`, `atan2`,
   `pow` and `hypot`, 100,000 inputs: the special values (zeros,
   subnormals, π/2, π, 3π/2 and 2π, the largest float, infinities, NaN;
   for the two-argument functions every pair of 16 values, which reach
   `pow`'s special rules, as listed at `SPECIALS_2`), then values drawn
   from mulberry32 in
   four kinds per function, covering the ranges the generators use and the
   hard cases (huge arguments for range reduction, exp's underflow and
   overflow, ln of subnormals, pow near 1 with large exponents, hypot
   across the whole exponent range). An FNV-1a hash over the inputs and one
   over the results, each value as its eight bytes, with every NaN as one
   quiet NaN (WebAssembly leaves a NaN's sign and payload to the machine).
   The doc comment of `Inputs` specifies the inputs exactly.

The fingerprint runs as a **resumable job**, and every target computes it
three ways: in one go, in steps of a fixed size, and in steps of another
size (`lp`: 1,000 and 65,521; the browser: 1,000, and the sizes `runJob`
picks: from 1,000 units, up to 4× a step towards 40 ms, afresh at each
part; 41 steps of up to 1,024,000 units at these sizes, each well under
40 ms). All three must equal `golden.json`. Around it, the WebAssembly side
also checks that buffers pass in and out intact (mulberry32 against the
prototype's JavaScript, value by value; 16 MB of `sin` each way in one call
and in four), that refusals leave the instance alive, that a cancel stops a
job within a step or two of when it was due and drops it, that a trap kills
the instance and a new one starts clean, and that no job or memory is left
behind.

A step ends early where a new part of the job begins (mulberry32, then each
function), since a unit's cost changes there, and reports the part the next
unit belongs to; when it changes, the browser sizes the next step afresh.
Without that, the step that crossed into the maths took 253 ms for a 40 ms
target. (A short step alone isn't the signal: a step can end exactly where
a part begins, and then the next one ran 156 ms.)

| Target | How | Command |
|---|---|---|
| The Mac, native | `cargo test` (debug build) and `lp golden` (release) | `npm test` |
| V8 | vitest in Node 24, the WebAssembly build | `npm test` |
| WebKit on the Mac, a stand-in for Safari | the built app's engine check in Playwright's WebKit, in the worker | `npm test`, or `npm run golden:webkit` |
| Safari on the phone | the engine check page, in the app's Web Worker, over HTTPS | `npm run serve`, then open `https://mac.lp.<domain>/#golden` |
| arm32v6-01 | `lp golden` and the engine's unit tests, cross-compiled for ARMv6 | `npm run golden:pi` |

The page runs by itself with `#golden` and posts its report back to the
server, which keeps it (`test-results/reports.jsonl`, not in git) and
prints its own verdict: PASSED only if every check passed, the fingerprint
is `golden.json`'s and the page was cross-origin isolated; STALE if the
page runs an engine or files the server no longer serves (a tab left open
across a rebuild). The page's own `ok` isn't trusted.

WebKit, Safari's engine, runs message tasks before timers: in a worker, a
job that yielded only through `MessageChannel` never let a timer fire, and
the phone's first run failed its cancel check for that reason (V8 didn't
show it). The fix is in `yieldToEventLoop` (`app/src/engine/jobs.ts`).
Playwright's WebKit 27.2 on the Mac reproduces it: with the old yield put
back, `npm run golden:webkit` fails the cancel check as the phone did,
while vitest in V8 stays green. So `npm test` runs the engine check in
WebKit too ([`scripts/golden-webkit.ts`](../../scripts/golden-webkit.ts)),
with the same verdict as the LAN server.

### Results, 2026-12-04 (engine 0.1.0)

Every target computed the same fingerprint, in every way it was asked to:

| Target | Result | Fingerprint, one go |
|---|---|---|
| Mac mini (M-series), native, debug and release | agrees; 20 unit tests pass | 20 ms (release) |
| V8: Node 24.22 | agrees, all checks pass | — |
| V8: headless Chrome 158 on the Mac, over HTTPS, in the worker | agrees, all checks pass | 25 ms |
| WebKit 27.2 (Playwright's) on the Mac, in the worker | agrees, all checks pass, three runs | 23 ms |
| Safari 27.2 on the iPhone (iOS 27.2.1), over HTTPS, in the worker | agrees, all checks pass, two runs | 20.8 ms, 19.8 ms |
| Chrome 158 on the iPhone (on WebKit, as on iOS), over HTTPS, in the worker | agrees, all checks pass, two runs | 21.3 ms, 20.0 ms |
| arm32v6-01 (Pi 1 B+, ARMv6, 700 MHz), release | agrees; 20 unit tests pass | 1,101 ms |

An earlier fingerprint, with fewer special values, agreed on each of these
it was run on (all but Chrome on the iPhone), Safari on the iPhone included
(20–21.7 ms in one go). The review of
2026-12-04 widened the specials before anything was committed, so engine
0.1.0 has had only this fingerprint in git.

**`libm` on the Pi 1**, a call on its own over the probe's inputs (`lp
golden`'s "libm alone", from the kept report
`test-results/golden-arm32v6-01.json`; a part's time also covers making the
inputs and hashing): sin 1.19 µs, cos 1.19, exp 0.57, ln 1.15, atan2 0.81,
pow 1.52, hypot 0.69. On the Mac the same loop takes 4–25 ns a call, but its core
overlaps independent calls, so the ratio (about 50 for sin, about 250 for ln)
overstates what a dependent computation sees. Against the platform's maths
`libm` costs nothing: the benchmark's flow (1,000 particles, 200 RK4 steps)
took 5.7 s with `libm` and 6.0 s with glibc's (on the Mac 58 ms and 49 ms;
recorded in [`bench/runtime/README.md`](../../bench/runtime/README.md)).

## A new engine version

A recipe regenerates the same paths only under the same engine version
(PLAN.md §2), so **the version changes whenever a golden hash changes.**
When a change to the engine moves the fingerprint (a new `libm`, a fix in
the input generator), `npm test` fails. Then:

1. raise `version` in [`Cargo.toml`](Cargo.toml);
2. `cargo run --release -p lp -- golden --emit > crates/engine/golden.json`;
3. run the golden test on all four targets again, and record the results
   here.

Two checks hold this together. The engine's tests refuse a `golden.json`
made for another engine version, so a raised version needs step 2. And
`npm test` compares `golden.json` with every committed version of it
([`scripts/golden-version.mjs`](../../scripts/golden-version.mjs)): a
fingerprint that differs from one committed under the same version fails,
before the commit and after it, so step 2 needs step 1. The check needs
the whole history (a shallow clone fails).
