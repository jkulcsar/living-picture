# The engine

The picture engine of [`PLAN.md`](../../PLAN.md) §3: one Rust crate,
compiled to WebAssembly for the browser (through
[`engine-wasm`](../engine-wasm/src/lib.rs)) and natively for the Pi and the
Mac (through [`lp`](../lp/src/main.rs), later the frame service). What the
browser previews is what the Pi draws, because both run the same code and
get the same bits.

So far it holds S1's items 1 to 3: the foundations (mulberry32, FNV-1a,
resumable jobs, the golden fingerprint) and a picture's way from its paths
to the paper: the composer, order, captions, the motion planner with the
budget, and the ink preview. Of S1 item 4, the generators, it holds the
first family, Chladni figures, on the contour tracer the cylinder and the
vortex street will share; the other six families follow.

## The modules

| Module | What it holds |
|---|---|
| [`geom.rs`](src/geom.rs) | points and rectangles in integer micrometres, within ±2³⁰ µm |
| [`paths.rs`](src/paths.rs) | paths, one pen each, and `paths.bin` version 1, their frozen form (its TypeScript twin is `app/src/engine/paths.ts`) |
| [`profile.rs`](src/profile.rs) | the frame profile; `Profile::a3` holds S1's assumed constants |
| [`ledger.rs`](src/ledger.rs) | the ink cap: how much line each 5 mm cell holds, against each pen's cap |
| [`compose.rs`](src/compose.rs) | the composer: clip to the picture, simplify (Douglas–Peucker to 0.1 mm, in windows of 1,024 points), cap (a run the cap would cut shorter than 2 mm gives its ink back) |
| [`order.rs`](src/order.rs) | merge (ends within 50 µm), drop (off by default), greedy order, 2-opt over 16 neighbours, join (gaps up to 0.3 mm); its links go through the ledger |
| [`picture.rs`](src/picture.rs) | `ComposeJob`: a picture and its caption through the composer and order, as one resumable job |
| [`plan.rs`](src/plan.rs) | the motion planner: the runtime benchmark's look-ahead planner, with Klipper's centripetal limit added; the budget |
| [`caption.rs`](src/caption.rs) | captions in Hershey's Roman Simplex: fitted to their box, at least 2 mm high, cut with "..." below that |
| [`generators.rs`](src/generators.rs) | the generator families (one so far), their parameters with their ranges (`Param`, which the app's inputs take through `engine-wasm`'s `lp_generator`), `vary(seed)` and labels, the area's bounds (10 to 1,200 mm a side), and `GeneratorJob`, any family as a resumable job (`engine-wasm`'s job kind 3) |
| [`generators/contours.rs`](src/generators/contours.rs) | contour lines: the prototype's marching squares and stitching, ported exactly; resumable, a row of the grid a unit |
| [`generators/chladni.rs`](src/generators/chladni.rs) | Chladni figures: the prototype's plate wave, defaults, `vary` and label, with parameter bounds (modes 1 to 20, levels 0 to 20); at the prototype's area, its lines to the micrometre (in WebAssembly too, against the prototype itself: [`prototype.test.ts`](../../app/src/golden/prototype.test.ts)) |
| [`ink.rs`](src/ink.rs) | the ink preview: each pen's density per pixel, and the paper's colour dimmed by `exp(−Σ absorb·density)` |
| [`job.rs`](src/job.rs), [`rand.rs`](src/rand.rs), [`hash.rs`](src/hash.rs) | resumable jobs, mulberry32, FNV-1a |
| [`golden.rs`](src/golden.rs), [`golden/picture.rs`](src/golden/picture.rs), [`golden/generators.rs`](src/golden/generators.rs) | the golden fingerprint |

Each module's doc says what it does, how, and why, with the measurements
behind its choices. [`FROM_RETRAJECT.md`](../../FROM_RETRAJECT.md) lists what
was ported from the prototype and the benchmark.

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
3. **The picture** ([`golden/picture.rs`](src/golden/picture.rs)): 1,200
   random walks from mulberry32 (seed 2026) and a caption, through the
   compose job, the planner and the ink preview at 2 px/mm. The walks are
   made to give every stage work: some start outside the picture and are
   clipped; every tenth is a tight knot at the centre with pen 0, whose cell
   would hold 8 times its cap; every thirteenth is a dot and every
   eleventh a stroke of 0.1 mm, which go through order, the plan and the
   preview as the app's do; every fifth uses pen 1; every seventh is cut
   into three pieces that come at the end, the middle one reversed, for
   merge to join. The fingerprint holds each stage's result:
   - the input, the caption and the composed paths: counts and a hash of
     their `paths.bin`;
   - the composed paths less those under 0.5 mm, as order's drop stage
     (off by default) leaves them;
   - the ledger, measured from the composed paths: its fullest cell, the
     cells over the cap, which must be none, a hash of every cell, and
     whether the ledger the compose job kept agrees;
   - the plan: counts, a hash over every field of every segment and pen
     event, the time and its three parts, the lengths, the lifts, and
     whether the planner that keeps only the budget gives the same one;
   - the ink preview: a hash of each pen's densities and of the RGBA.

   Floats are written as their shortest decimal strings, so no JSON parser
   rounds them. The picture has its own profile and options, copies of
   `Profile::a3`'s values and the defaults, so refitting those doesn't move
   it.
4. **The generators** ([`golden/generators.rs`](src/golden/generators.rs),
   since engine 0.3.0): each family's defaults, then its `vary(seed)` for
   seeds 1 and 2, drawn in the picture part's profile's picture (the kit's,
   404 × 281 mm at (8, 8) mm) and composed with its options, with no
   caption. For Chladni that is modes 3 and 7 with 7 levels, 5 and 8 with
   5, and 2 and 9 with 6. For each picture:
   - the raw paths and the composed ones: counts and a hash of their
     `paths.bin`;
   - the composed picture's ledger, measured from its paths: its fullest
     cell, the cells over the cap, which must be none (the S1 gate), a hash
     of every cell, and whether the compose job's ledger agrees.

   No plan and no ink preview: the picture part covers them, and here they
   would cost the Pi 1 about a second a picture. The part takes 11–12 ms
   on the Mac (`lp golden`, release) and about 1.6 s on the Pi 1 (the
   results for 0.3.0, below).

The fingerprint runs as a **resumable job**, and every target computes it
three ways: in one go, in steps of a fixed size, and in steps of another
size (`lp`: 1,000 and 65,521; the browser: 1,000, and the sizes `runJob`
picks: from 1,000 units, up to 4× a step towards 40 ms, afresh at each
part; 96 steps of up to 1,024,000 units since engine 0.3.0, 34 of them
in the generator part, each under 40 ms in V8 on the Mac). All three must
equal `golden.json`. Around it, the WebAssembly side
also checks that buffers pass in and out intact (mulberry32 against the
prototype's JavaScript, value by value; 16 MB of `sin` each way in one call
and in four), that refusals leave the instance alive, that a cancel stops a
job within a step or two of when it was due and drops it, that a trap kills
the instance and a new one starts clean, and that no job or memory is left
behind.

A step ends early where a new part of the job begins (mulberry32, then each
function, then each stage of the picture, then each stage of each
generator picture), since a unit's cost changes there, and reports the part
the next unit belongs to; when it changes, the browser sizes the next step
afresh.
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

### Results, 2026-12-05 (engine 0.3.0)

Engine 0.3.0 adds the generator part (part 4) with Chladni figures, and ABI
3 the calls the page draws them through (`lp_generator`, job kind 3).
Every target computed the same fingerprint, in every way it was asked to:

| Target | Result | Fingerprint, one go |
|---|---|---|
| Mac mini (M-series), native, debug and release | agrees; 237 unit tests pass in the debug build, 236 in release (one checks a debug assertion), one ignored | 69–71 ms (release, three runs) |
| V8: Node 24.22 | agrees, all checks pass | — |
| V8: headless Chrome 158 on the Mac, over HTTPS, in the worker | agrees, all checks pass, two runs | 120 ms, 119 ms |
| WebKit 27.2 (Playwright's) on the Mac, in the worker | agrees, all checks pass, two runs | 122 ms, 108 ms |
| Safari 27.2 on the iPhone, over HTTPS, in the worker | agrees, all checks pass, five runs | 81–114 ms |
| arm32v6-01 (Pi 1 B+, ARMv6, 700 MHz), release | agrees; 236 unit tests pass, one ignored; two runs | 7,609 ms, 8,089 ms |

Chrome on the iPhone wasn't run for 0.3.0.

The generator part's stages, in milliseconds, for its three Chladni
pictures together (a picture's stages come round again for the next; `lp
golden` on the Mac, the median of three runs, and on the Pi, its second
run; the median of the page's five reports on the iPhone):

| Stage | Mac, native | iPhone, Safari | arm32v6-01 |
|---|---:|---:|---:|
| values: the plate wave on the grid | 2.7 | 3.9 | 320 |
| contours: marching squares and stitching | 5.5 | 6.1 | 826 |
| clip, simplify, cap | 1.5 | 2.0 | 285 |
| merge | 0.1 | 0.1 | 23 |
| greedy order | 0.1 | 0.1 | 8 |
| 2-opt lists | 0.7 | 0.7 | 34 |
| 2-opt | 0.1 | 0.5 | 21 |
| join | 0.8 | 1.2 | 111 |
| all of them | 11.5 | 14.6 | 1,629 |

The Pi 1 took about 140 times the Mac's time over these stages: 1.63 s,
where the whole fingerprint took 8.1 s in one go (in its first run 1.55 s
and 7.6 s; 6.1 s with 0.2.0). `lp golden` times the parts in a pass of
their own, before the run in one go. The picture part's stages took about
what they took with 0.2.0 on the Mac and the iPhone. On the Pi one of
them, clip, simplify, cap, took 447 ms in the first run and 570 ms in the
second, against 448 with 0.2.0; the other eight differed by at most 6 %
between the two runs.

**The page** (`/#chladni`) draws Chladni's defaults at A3 with today's
caption: the generator job, its lines on the canvas (the first preview),
then the caption, the compose job, the budget and the ink preview (the
full picture), all in the worker but the drawing. Its times run from the
draw's start (as a tap on Draw starts it; the page, the worker and the
engine are loaded by then) to the return of the canvas call that draws;
on the iPhone, one run, the first draw after the page loaded:

| Browser | Canvas | First preview | Full picture |
|---|---|---:|---:|
| Safari 27.2 on the iPhone, over HTTPS | 370 CSS px wide at 3×: 3 px/mm, 1,260 × 891 | 22 ms | 63 ms |
| WebKit 27.2 (Playwright's) on the Mac, at a phone's size, two runs | 390 × 844 at 3×: 3 px/mm, 1,260 × 891 | 15 ms, 14 ms | 51 ms, 48 ms |
| headless Chrome 158 on the Mac, over HTTPS, two runs | 640 CSS px at 1×: 2 px/mm | 16 ms, 12 ms | 45 ms, 38 ms |

On the iPhone: the parameters 1.4 ms, the generator job 15.8, its lines
5.1; the caption 0.6, the compose job 8.1, the budget 5.5, the ink
preview 26.0 and its drawing 0.4. With the caption, the defaults draw in
12.8 minutes (23.8 m of line, 262 lifts; 12.2 minutes, 23.6 m and 198
lifts without it, as `chladni.rs` gives), their fullest 5 mm cell at 38 %
of its cap.

The cancel check stopped the job 71–73 ms after the cancel was due on the
iPhone and 73–74 ms in Chrome on the Mac, as with 0.1.0. In WebKit on the
Mac it took 73 ms in one run (`npm run golden:webkit`, after 12 steps) and
33 ms in the next (`npm test`, after 11): a timer gets its turn at every
second 40 ms step (`yieldToEventLoop` in `app/src/engine/jobs.ts`), so the
cancel waits a step more or less. The iPhone's 33 ms with 0.2.0 was the
same 11-step case.

### Results, 2026-12-04 (engine 0.2.0)

Engine 0.2.0 adds the test picture (part 3). Every target computed the
same fingerprint, in every way it was asked to:

| Target | Result | Fingerprint, one go |
|---|---|---|
| Mac mini (M-series), native, debug and release | agrees; 211 unit tests pass in the debug build, 210 in release (one checks a debug assertion), one ignored | 57 ms (release) |
| V8: Node 24.22 | agrees, all checks pass | — |
| V8: headless Chrome 158 on the Mac, over HTTPS, in the worker | agrees, all checks pass | 103 ms |
| WebKit 27.2 (Playwright's) on the Mac, in the worker | agrees, all checks pass | 91 ms |
| Safari 27.2 on the iPhone, over HTTPS, in the worker | agrees, all checks pass | 98 ms |
| arm32v6-01 (Pi 1 B+, ARMv6, 700 MHz), release | agrees; 210 unit tests pass, one ignored | 6,097 ms |

The ignored test is the planner's finely sampled straight line in 40
directions (about 4 s in a debug build); the default run has 4 of them. Chrome on the iPhone,
which runs on Safari's WebKit, wasn't run for 0.2.0.

The picture's stages, in milliseconds (`lp golden` on the Mac and the Pi,
the page's report on the iPhone):

| Stage | Mac, native | iPhone, Safari | arm32v6-01 |
|---|---:|---:|---:|
| make the test picture | 2.8 | 3.2 | 242 |
| clip, simplify, cap | 2.4 | 3.4 | 448 |
| merge | 0.2 | 0.2 | 45 |
| greedy order | 0.1 | 0.2 | 18 |
| 2-opt lists | 1.5 | 1.6 | 73 |
| 2-opt | 0.5 | 1.8 | 83 |
| join | 1.0 | 2.1 | 193 |
| plan: the planner, then the budget alone | 10.2 | 13.1 | 689 |
| ink: each pen's density, then the preview, at 2 px/mm (840 × 594) | 18.6 | 21.3 | 2,654 |
| all of them | 37.3 | 46.8 | 4,444 |

The cancel check stopped the job 73–75 ms after the cancel was due in
WebKit and Chrome on the Mac (Chrome took 73–75 ms with 0.1.0 too), and
33 ms on the iPhone (73 ms in each of its four 0.1.0 runs). The check
allows 250 ms.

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
golden`'s "libm alone" in the 0.1.0 run, whose report later runs have
overwritten: `test-results/golden-arm32v6-01.json` holds the latest run's; a part's time also covers making the
inputs and hashing): sin 1.19 µs, cos 1.19, exp 0.57, ln 1.15, atan2 0.81,
pow 1.52, hypot 0.69. On the Mac the same loop takes 4–25 ns a call, but its core
overlaps independent calls, so the ratio (about 50 for sin, about 250 for ln)
overstates what a dependent computation sees. Against the platform's maths
`libm` costs nothing: the benchmark's flow (1,000 particles, 200 RK4 steps)
took 5.7 s with `libm` and 6.0 s with glibc's (on the Mac 58 ms and 49 ms;
recorded in [`bench/runtime/README.md`](../../bench/runtime/README.md)).

## Known limits

Each is stated, with its numbers, in the module's doc:

- **The ink preview** (`ink.rs`) uses assumed constants until the scan of
  the ink test sheet (S2), which will also settle two limits. Corners and
  loops tighter than a few line widths read too dark inside and too light
  outside (each segment is a rectangle with butt ends; the caption's full
  stop reads 2.7 layers at 8 px/mm). Partial coverage previews darker,
  most below about 3 px/mm: a hatch covering half the paper reflects 0.55
  of the paper's light, and the preview gives 0.30 at 2 px/mm and 0.51 at
  20.
- **The centripetal limit** (`plan.rs`) takes its angles over 0.25 mm, so
  rounding to the micrometre doesn't slow straight lines. It holds for
  curves whose features are larger than that (radii from about 0.5 mm);
  a wiggle tighter than that gets only the junction deviation's bound, as
  in the benchmark. The composer's simplification to 0.1 mm keeps such
  wiggles out. An exact reversal of short steps far from the origin can
  pass at a speed of rounding noise (up to about 10⁻⁴ mm/s) instead of 0.
- **The benchmark's twin** (the planner without the centripetal limit,
  for the tests only) gives the benchmark's bits for drawings with no
  corner within 0.081° of a reversal; its pinned drawing has none.
- **Lengths in the plan** come from the points' mm values, so they carry
  their rounding: 6·10⁻¹¹ of a 1 µm step on A3, 2.3·10⁻⁷ at 2³⁰ µm.
- **`plan` returns the whole plan at once**, 128 bytes a segment
  (`budget` keeps none of it). The planner works path by path, each path
  starting and ending at rest, so S4b can hand the bridge one path at a
  time.
- **The compose job never splits a path:** a step that starts on a path
  longer than its budget runs that path whole, and can't be cancelled
  meanwhile. Simplifying costs most on a path that keeps every point: a
  zigzag of two million points took 6 s in one step in V8 on the Mac as a
  fresh instance's first job, 1.4–1.6 s once V8 had optimised the module
  (a spiral as long, 0.2 s). Single-line pictures (S2's photo styles) may
  need the stage made resumable within a path.
- **The browser takes pictures of up to half a million paths and two
  million points** (`engine-wasm`'s `LIMITS`; a composed picture may hold
  up to three million, and a caption is held to what `lp_caption` makes),
  so every call stays within 170 MB of WebAssembly memory (measured in
  V8; the module's doc lists each call). What a phone allows hasn't been
  measured. `lp_budget` and `lp_ink` are meant for composed pictures: on
  raw input they can take seconds in one call.
- **The cap judges a closed path's first and last runs apart**, so what it
  leaves of a small ring over the cap can depend on where the ring starts
  (`compose.rs`, `cap_path`).
- **Order's first estimate** (`order.rs`, `POPS_PER_PATH`) is set for
  random strokes, the slowest kind to order. For regular pictures of
  200,000 paths and more it is 2 to 6 times too high: a progress bar stops
  short, then jumps to the end.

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
