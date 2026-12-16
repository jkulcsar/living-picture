# Living Picture: the software plan

*The software track of [`LIVING_PICTURE.md`](LIVING_PICTURE.md), the
build plan for the frame, which moved here from retraject on 2026-12-10.
It began as retraject's
[`LIVING_PICTURE_SOFTWARE.md`](https://github.com/jkulcsar/retraject/blob/b1ed0bf/LIVING_PICTURE_SOFTWARE.md)
(draft of 2026-12-03, commit b1ed0bf) and moved here as this
repository's founding plan, updated with the decisions, measurements and
research since. An independent review (Fable, 2026-12-04) checked it
against the benchmark, the research and the bridge's code; its findings
are applied. Written for the project's owner, who is the "you" in it.*

**Status, 2026-12-05:** S0 is done. The record-rate test of S4a has its
first results (§7), and HTTPS on the LAN is set up for the Mac (§6). S1's
items 1 to 3 are done: the engine has the composer, order, captions, the
motion planner with the budget and the ink preview. Item 4 has its first
family, Chladni figures, end to end (engine 0.3.0, ABI 3): at the
prototype's area it draws the prototype's lines to the micrometre, the
golden test with its pictures agrees on the four targets (the Mac, V8,
Safari on the phone, arm32v6-01), and a page draws it with its budget and
ink preview, on the phone in 22 ms to the first preview and 63 ms to the
full picture (`crates/engine/README.md`). `npm test` also runs the golden
test and that page in WebKit on the Mac. The other six families are next.
Decisions so far are in §13. The open questions in §14 need answers before
or during S1 and S2.

The research behind this plan:

| Report | Question |
|---|---|
| [`bench/runtime/README.md`](bench/runtime/README.md) | Node 22 or Rust on the Pi 1? Measured: Rust |
| [`docs/research/cad-import.md`](docs/research/cad-import.md) | How to bring DXF, DWG, STL and other CAD files in |
| [`docs/research/photo-to-plot.md`](docs/research/photo-to-plot.md) | How Stoli's charcoal-style photo drawings are made (first pass) |
| [`docs/research/raster-to-line.md`](docs/research/raster-to-line.md) | Every family of raster-to-line algorithm, compared, and what to build |
| [`docs/research/gpu-acceleration.md`](docs/research/gpu-acceleration.md) | Can the Mac's, the phone's or the Pi's GPU help? |
| [`bench/runtime/record_rate.sh`](bench/runtime/results-rate/README.md) | Can the Pi 1 feed two motors at 1/8 microsteps while serving the app? Measured: only with the bridge at real-time priority |
| [`bench/https-probe/`](bench/https-probe/README.md) | What does plain http cost on the phone, and what does HTTPS give back? Measured |

## 1. What the software has to do

Seen from the wall, the frame draws a new picture every few hours, keeps
every drawing on the paper roll and later rolls them back into view. It
does this alone: no cloud, no browser at run time. Two commercial wall
robots, Scribit and iBoardbot, stopped working when their makers' servers
went down.

Seen from a phone or the Mac, there is an app, served by the frame itself,
to choose what it draws and to see what it is doing.

The jobs, grouped:

| Job | What it covers |
|---|---|
| Make pictures | generators; SVG and CAD files (DXF, DWG through the Mac, STL); photos turned into charcoal-style line drawings; the composer (clip, simplify, join, ink cap); path order; budget; captions |
| Draw them | the motion plan for CoreXY and the pen, step encoding, playing through the bridge, the pen servo, homing |
| Live with them | the schedule (live and gallery modes), quiet hours, the paper roll and its margin marks, power cuts, failures, the log |
| Show and steer | the app: what is on the wall now, the studio, imports, the queue, the gallery, manual controls, settings |

The host is a Raspberry Pi 1 B+: one ARMv6 core at 700 MHz, 426 MB of
usable memory, an SD card with 54 GB free. Its limits shape the plan (§9).

## 2. Architecture

```
 Phone or Mac: a browser on the home WiFi             Frame Pi (Pi 1 B+)
┌──────────────────────────────────────┐            ┌──────────────────────────────────────┐
│ app (TypeScript, Preact)             │ https + wss│ frame service (Rust: axum, tokio)    │
│  Now · Studio · Import · Queue ·     ├───────────►│  API · app files · journal           │
│  Gallery · Controls · Journal        │◄───────────┤  scheduler · player · engine         │
│ Web Worker:                          │ live status│        │ ws://127.0.0.1:8765         │
│  engine (Rust → WebAssembly)         │            │        ▼                             │
│  importers (TypeScript)              │            │ bridge (Rust) → pigpiod              │
└──────────────────────────────────────┘            └────────┬─────────────────────────────┘
                                                             │ GPIO
                                                             ▼
                                  shield + drivers → M1, M2 (CoreXY), M3 (paper)
                                  pen servo · hall sensors · mark sensor · tilt sensor

 On the Mac only: DWG → DXF with ODA File Converter; building the service for the Pi.
```

| Component | Where | Language | State |
|---|---|---|---|
| **Engine** | the browser (WebAssembly in a Web Worker) and the Pi (native) | Rust, one crate, no I/O | new; `bench/runtime/rust` showed one Rust crate running natively and in WebAssembly |
| **Importers** | the browser, in the same Web Worker | TypeScript, on existing parsers | new |
| **App** | the browser, served by the Pi | TypeScript, Preact | new |
| **Frame service** | the Pi, a systemd service | Rust (axum, tokio) | new |
| **Bridge** | the Pi, a systemd service | Rust | the Python bridge (`pi/bridge/`) serves the bench; version 2 is written in Rust (§7) |
| **pigpiod** | the Pi, a systemd service | C | installed |

Five principles:

- **One engine, two places.** One Rust crate is compiled to WebAssembly for
  the browser and natively for the Pi. What you preview is what gets drawn.
  For the planner and the encoder this is measured: TypeScript,
  WebAssembly, the Mac and the Pi gave the same FNV hash over 7.6 million
  records. For `sin`, `cos`, `exp` and the like it holds by construction
  (§3), and the golden test is there to show it.
- **Pictures are frozen paths.** A picture is its recipe (where it came
  from, its parameters and seed, the engine version) and its paths, in
  integer micrometres per pen. The paths are what gets drawn: the Pi never
  regenerates a photo or re-reads a CAD file, and a recipe regenerates the
  same paths only under the same engine version. Motion plans and step
  records are derived and can be recomputed, for example after a
  calibration change.
- **Heavy work stays off the Pi.** Photos and CAD files are converted in the
  browser, on the phone or the Mac. The Pi checks a picture against its own
  profile (§5), plans its motion and plays it.
- **The Pi owns the drawing.** The app is a remote control. Closing it, or
  the phone being away, changes nothing on the wall.
- **Only the bridge is real-time.** Everything else may be slow, and is
  kept from competing with the bridge for the one core: by process
  priorities, and by doing engine work between drawings (§5).

## 3. The engine

```
generators ───────┐
photo sketcher ───┼─► composer ────────► order ──────► planner ──────► encoder
imported paths ───┘   clip, simplify,    join,         CoreXY, pen     bridge
                      join, ink cap      2-opt         events, budget  records
```

**One Rust workspace:**

| Crate | What it is |
|---|---|
| `engine` | the library: no I/O, no clock, no threads; everything in this section |
| `engine-wasm` | the browser's thin interface: a few plain `extern "C"` exports with no glue code, as in `bench/runtime/rust/src/lib.rs` (82 KB there, with scalar arguments only). Paths, images and records cross as byte buffers in WebAssembly memory (alloc, free, call), built and tested in S1 (ABI 3 since S1 item 4's first family, documented in its `lib.rs`). `wasm-bindgen` only if it grows awkward |
| `frame` | the frame service (§5), using `engine` natively |
| `lp` | a command line for the Mac: any engine stage on files, photos included. For tests, batch runs and the Cooper-mode check in §4.3 |

**Same bits everywhere, by construction:**
- all maths through the `libm` crate, never `std`'s `sin`, `cos`, `exp`,
  `ln`, `powf` and the like. The GPU research measured `sin`, `exp` and `ln`
  differing by one bit between native and WebAssembly on 4–10 % of inputs.
  A clippy `disallowed_methods` list enforces it, and a dependency that does
  float maths enters the engine only with a golden test over its output;
- seeded integer random numbers: mulberry32, as in the generator prototype,
  so a prototype seed gives the same random stream, and the same
  picture when run at the prototype's area (the S1 gate);
- no relaxed SIMD, and no result that depends on an order the machine
  picks: hash-map iteration, or the order an unstable sort leaves equal
  elements in. No float operation whose result is the target's choice
  either: `algebraic_*`, float `max`/`min` on signed zeros. The clippy list
  refuses all of these but relaxed SIMD, which nothing enables; a test
  checks the WebAssembly module declares no SIMD (measured in S1:
  `crates/engine/README.md`);
- integers wherever a result is stored: paths in micrometres, step ticks.

**Tests:**
- **The golden test** proves the builds agree:
  1. a maths probe: an FNV hash over the raw bits of `libm`'s `sin`, `cos`,
     `exp`, `ln`, `atan2`, `pow` and `hypot` on 100,000 fixed inputs each;
  2. an FNV hash over every byte of the frozen paths of each generator
     family and of the sketcher, never a sum (the benchmark's flow checksum,
     a sum of coordinates, stayed the same when 5 % of its `cos` and `exp`
     results were changed by one bit), and of a test picture through the
     composer, order, the planner and the ink preview (since S1 item 3);
  3. run natively on the Mac, as WebAssembly in V8 and in Safari on the
     phone, and natively on arm32v6-01. All must agree. The engine version
     changes whenever a golden hash changes.
- **Invariant tests** prove the builds are right:
  - the planner never exceeds the pen's speed or acceleration along a
    segment, keeps every corner speed within the junction-deviation bound,
    is continuous in speed, passes every vertex and ends every path at
    rest;
  - the encoder keeps retraject's invariants (exact step counts, minimum
    step spacing, the absolute step grid, home on a closed drawing), and no
    record is shorter than the bridge's minimum;
  - `lp` decodes records back into positions and compares them with the
    paths, to within one step.

**Long jobs are resumable.** A call into WebAssembly runs to its end, and a
worker cannot read a "cancel" message meanwhile; a shared cancel flag would
need SharedArrayBuffer, which only the HTTPS app has (§6). So long stages
(the sketcher, 2-opt, sweeps) work in steps: `start` returns a job,
`step(job, n)` runs at most n iterations (it ends early where the cost of
an iteration changes, and reports the new part, so the worker sizes the
next step afresh) and returns progress and new strokes,
`finish` returns the result. The worker sizes n to about 30–50 ms, posts a
preview between steps, and cancels by dropping the job. The result must not
depend on n; the golden test runs each job with two step sizes.

**Modules:**

- **Paths.** Polylines in integer micrometres, grouped by pen. `paths.bin`
  starts with a magic number and a format version, then delta-varints
  (about 0.1 MB per 100 m of line).
- **Composer.** From the prototype (`prototypes/generators/`): clipping
  to the area, simplifying to 0.05–0.1 mm, joining ends, and the ink cap:
  a ledger of line per 5 mm cell across all pens. About 45 mm for a
  fineliner; the ballpoint's comes from the hardware plan's stack test.
- **Order.** Merge touching ends, greedy nearest-neighbour with reversal on
  a uniform grid, then a neighbour-list 2-opt. Measured on 5,000 strokes:
  94–99.5 % less pen-up travel in milliseconds, then 17–23 % more in
  13–52 ms. Optional pen-down joins for short gaps over dark areas.
  Dropping strokes under 0.5 mm is an option for photo drawings, where each
  costs a pen lift in a light area (`docs/research/raster-to-line.md`); a
  picture's own dots and short strokes stay by default, and so do a
  caption's.
- **Captions.** Family, parameters, seed and date in the margin, in a
  single-stroke Hershey font; photos and CAD files are captioned with
  their style or file name. The caption's ink counts in the ledger and its
  time in the budget. Whether it shows the day the picture was made or the
  day it is drawn is question 3 (§14); in the second case the Pi makes the
  caption's strokes when the drawing starts. The same font draws text from
  CAD files.
- **Motion planner.** Look-ahead with constant acceleration: trapezoidal
  speed profiles, corner speeds from a junction deviation of 0.05 mm, pen
  up and down as events at rest. The benchmark's planner
  (`bench/runtime/rust/src/plan.rs`) is its seed. S1 added Klipper's
  centripetal limit, since the junction deviation alone took a circle in
  short chords at 2.5 times the acceleration sideways; taken over a
  0.25 mm baseline, so rounding to the micrometre doesn't slow straight
  lines, it makes the benchmark's drawing 17 % slower. It also produces the
  **budget**: drawing time in minutes, line length and pen lifts. It is in
  the engine from S1, so every budget the studio shows is in real minutes.
- **Encoder.** CoreXY step records for the bridge: motor A follows
  k·(x + y), motor B k·(x − y), on a 20 kHz grid, merged with keep-alives
  and kept on an absolute step grid. Ported from retraject's `encode.ts`
  through the benchmark's `encode.rs`, with one fix: steps of the two
  motors on the same tick share one record across segment boundaries too.
  The benchmark's version leaves 96 records with a gap of 0 µs in 7.6
  million, which the real bridge refuses.
- **Ink preview.** How the paper will look: paper × exp(−absorption ×
  density), per pen, in linear light, with constants fitted from a scanned
  test sheet (§11, S2 and S5).
- **Photo preparation.** Levels, local contrast, unsharp masking, the
  background fade, edge-preserving smoothing and the structure tensor
  (§4.3). Only decoding the photo and the ML helpers are outside the
  engine.

**Speed.** Rust in WebAssembly beat TypeScript by about 1.2–4× in the
runtime benchmark, and by only 1.1–1.35× on the photo sketcher's loop in
the raster-to-line research, where a cold first call was even slower. The
reason for Rust in the browser is therefore one implementation, not speed.
Hand-written WebAssembly SIMD can come later for browser-only hot loops
such as photo filters.

## 4. Pictures in

Every source ends as paths in the composer. Generators, photo preparation
and the photo sketcher are in the engine. File importers are TypeScript in
the browser, because the best parsers are JavaScript libraries and the Pi
never sees the files; they hand text to the engine's Hershey font through
`engine-wasm`. The consequence: files can be imported only in a browser,
not by `lp` or on the Pi, and the later mobile app wraps the web app
unless the importers are ported.

### 4.1 Generators

The seven families of the prototype in
[`prototypes/generators/`](prototypes/generators/README.md) (moved here
from retraject on 2026-12-12), ported to Rust: Chladni figures, flow past
a spinning cylinder, the Kármán vortex street, the Bohmian double slit,
the harmonograph, curl-noise flow and sweeps. Each is a pure function of
its parameters, its area and a seed. The prototype drew for 460 × 330 mm
(sweeps for 350 × 330 mm); the port takes the area as a parameter and
draws for the kit's 420 × 297 mm.

Their budgets come out longer than the prototype's. The prototype
estimated `down/50 + up/200 + 0.24 s per lift`, with no acceleration and
pen-up travel at 200 mm/s; the planner's minutes, with pen-up travel at
60 mm/s (§9), came out 47 % longer on the benchmark's mock drawing. So each
family's defaults are re-tuned to its budget: about 40 minutes for the
fineliner families, an hour or more for sweeps.

Because they are in the engine, a curator on the Pi can later generate
pictures without the app (S8). That is slow there: the benchmark's small
flow (1,000 particles, 200 steps) took 6.4 s with the platform's maths library,
127 times the Mac's time. `libm` doesn't make it slower: run again in S1,
side by side, the flow took 5.7 s with `libm` and 6.0 s with glibc's
(`bench/runtime/README.md`), and a `libm` call costs 0.6–1.5 µs on the
Pi 1 (`crates/engine/README.md`). A full
sweep should take minutes. It runs between drawings, at low
priority.

### 4.2 SVG and CAD files

From [`cad-import.md`](docs/research/cad-import.md). SVG, DXF and STL
first; the rest when a real file needs it.

| Format | How |
|---|---|
| SVG | transforms and units applied, curves flattened at 0.1 mm, layers mapped to pens |
| DXF | ASCII only (a binary DXF is refused with a clear message). `dxf`'s parser (MIT), with our own handling of blocks, layers, colours, units, curves, text (Hershey) and hatches (capped, with a warning); not its `toPolylines()` |
| DWG | converted once on the Mac with ODA File Converter to ASCII DXF, then imported. A dropped `.dwg` shows those steps. If DWG inside the app becomes essential: acadrust (MPL-2.0, builds to WebAssembly) before LibreDWG (GPL-3.0) |
| STL | a "3D to drawing" mode: hidden-line silhouettes and creases from a chosen view, plus contour slices (three.js, three-mesh-bvh, three-edge-projection). Shaded hatching later |
| Later | OBJ and 3MF (three.js loaders); HP-GL and G-code (small parsers of our own, with a pen-up/down rule per source); PDF and AI (pdf.js, loaded only when needed); STEP and IGES only if you use parametric CAD; EPS converted outside the app |

- **Model space only** at first. A file whose model space is empty is
  reported as a paper-space drawing.
- **three-edge-projection** is young (v0.0.11, on GitHub only), so it is
  benchmarked before we rely on it. The fallback is our own ray-cast pass
  on three-mesh-bvh.
- **DXF tests** compare each import with ezdxf's output on the Mac.
- Every import is fitted to the area, or kept at true scale when it fits
  (question 18), shows its budget, and goes through the composer like
  anything else.

### 4.3 Photos

From [`raster-to-line.md`](docs/research/raster-to-line.md), whose §4
supersedes the build list in
[`photo-to-plot.md`](docs/research/photo-to-plot.md) §5.

**The look.** Stoli's charcoal-style drawings come from Scott Cooper's
open-source Drawbot_image_to_gcode_v2, which he customised: a greedy loop
that keeps walking short straight strokes towards the darkest remaining
line of the photo and lightens a working copy under each stroke. That
gives chaotic darks, a slanted "/" hatch in the mid-tones and long thin
zigzags in the lights; the code lifts the pen only between squiggles. His
settings are unknown.

**Our budget draws a lighter version.** His drawings hold at most about
1.1–1.26 km of 0.45 mm line (12–14 h at 25 mm/s) on a sheet about a metre
tall. Scaled to A3 with a 0.3 mm pen, that is roughly 260–300 m if a
picture fills his 865 × 920 mm print area; a comparable DrawingBotV3 piece
by another builder works out at about 410 m. At our speeds a short-stroke
sketch averages 16–22 mm/s, so a 40-minute picture holds about 35–60 m.
The ink cap (45 mm of line per 5 mm cell for a fineliner) also limits the
darkest tone to a mid-grey: about 42–54 % coverage with a 0.3 mm pen. A
broader pen for the darks would go darker, and so would the ballpoint if
the stack test confirms a higher cap (the sweeps prototype's 300 mm per
cell is a placeholder).

**What to build, in order:**

1. **A budget-calibrated greedy darkest-line sketcher** (the report's
   §4.1). It works on "need", the target darkness not yet drawn, and
   respects the ink cap when it erases and when its rays reach a full cell.
   The budget is set in minutes. The sketcher still calibrates to a line
   length: a quarter-resolution trial's paths are ordered and planned, the
   planner's minutes per metre turn the minutes into a line budget, and
   the calibration repeats once or twice until the planned time is within
   about 10 % of the budget. A "Cooper mode" preset reproduces the
   original's settings on screen; comparing its stroke angles, light-area
   share and chain lengths with Stoli's photos tests the hypothesis in
   about a day. If they don't match, a Sketch Squares variant is an hour's
   probe on top.
2. **A viewing-distance score and structure steering** for the same loop
   (the report's §4.2): strokes judged by how the picture looks from the
   frame's viewing distance, and bent along wrinkles and hair in the
   mid-tones. It fixes the portrait failures of the plain loop: overshoot
   into white, and pupils drawn over and over. Built in S2 if the first
   portrait shows them.
3. **Fine-step nested hatching:** a quick, predictable pencil or engraving
   mode, and a light-tone layer under the sketch for faces.
4. **Tone-spaced streamlines**, with eikonal contours as a variant: an
   engraving style with few pen lifts.
5. **Impressionist dashes**, chained by pen-down links.

Items 3–5 come after the first drawings on paper (§11, "Later"). A contour
accent layer (XDoG edges, 3–9 m) and a spiral or TSP line are not planned.

**Around the sketcher**, all in the Web Worker:
- **Preparation:** decode, rotate, crop to the frame's aspect (or place a
  portrait-format photo upright, question 4); a subject mask; levels,
  local contrast (CLAHE), a faded background; optional edge-preserving
  smoothing; a highlight mask so light areas stay clean.
- **The subject mask** starts without ML: an iPhone "lifted subject" PNG.
  Later, optional ML helpers outside the engine: a tap-to-mask
  (SlimSAM, Apache-2.0, through ONNX Runtime Web) and face landmarks
  (MediaPipe, Apache-2.0, its own runtime) so eyes and mouths stay clean.
  Over HTTPS they can use threads and WebGPU (§6); without them SlimSAM's
  encoder takes about 3 s on a phone (estimate).
- **Order and joining** as in §3, sorted within 5–10 tone bands so the
  darks come first and the ink dries.
- **A preview that predicts the paper**, from the ink model in §3.

**What the Pi receives:** the paths, the recipe (style, parameters, seed,
the photo's hash), a thumbnail and the budget. Not the photo.

**Licences.** Cooper's code and DrawingBotV3 are GPL-3.0. Unless this
project is GPL-3.0 too (question 1), the sketcher is written clean-room:
from `raster-to-line.md` §4.1 and DrawingBotV3's public documentation,
without opening their sources, and without working from `photo-to-plot.md`
§2 or `raster-to-line.md` §1's walk-through of the code, which were written
from those sources. Its tests are written from behaviour (line lengths,
angle statistics, ink per cell), and the provenance is recorded in the
repository.

## 5. The frame service

The service on the Pi, in Rust. It runs the frame and answers the app. The
benchmark's version started in 0.05 s, used 2.6 MB of memory and 1.2 ms of
CPU per status request.

**Store.** Files on the SD card:
- `pictures/<id>/`: `recipe.json`, `paths.bin` and a thumbnail;
- `plans/<id>.records`: the step records, derived. A 42-minute drawing is
  7.6 million records, 30 MB. The encoder makes them at about a million a
  second on the Pi, at least 200 times faster than they can play, so S4b
  decides whether to keep record files at all or to encode while playing,
  which costs about 0.3 % of the core and saves SD writes.
- the **journal**: an append-only file of everything that happens, such as
  picture added, drawing started, path 412 finished, paper advanced,
  powered on, homed. It rebuilds the service's state at start (the queue,
  the roll's position, what is on the wall) and doubles as the log the app
  shows.

**Picture format and checks.** This is the Pi's only protection against a
bad picture.
- `recipe.json` names the format version, the engine version and the frame
  profile the picture was made for. Picture ids are given by the Pi.
- The **frame profile** is served at `/api/profile`: drawable area,
  visible window, margins for the caption and the registration mark, the
  pens with their ink caps, speeds. The studio uses it, or a built-in
  default when it runs without the Pi.
- On upload the Pi refuses files over 5 MB or over set counts of paths and
  points. Before drawing it checks the bounds and the ink ledger against
  its current profile and plans the time. A picture that fails is marked
  "does not fit", with the reason, and never drawn.
- Journal events carry a version; an unknown event is skipped, not fatal.

**Surviving power cuts.**
- When a drawing finishes, the service writes a snapshot of its state
  (temporary file, synced, renamed) and starts a new journal file. It keeps the
  two latest snapshots. At boot it loads the newest good one and folds only
  the journal after it; if that one is damaged, it loads the one before and
  folds the files after it. A journal file is pruned only when a newer
  verified snapshot exists; old files stay as the log, up to a set size. Folding costs 2.4 s per
  100,000 lines, about ten weeks of drawing at six pictures a day, and it
  grows without end, hence the snapshots.
- A cut-off last line is ignored.
- The journal is synced on state changes (picture added, queue changed,
  drawing started or finished, paper advanced), not on progress. Progress
  is written every 10 s or every few paths.
- A picture's files are written and synced before its journal line, which
  carries a checksum of `paths.bin`.
- The bridge acknowledges records when it turns them into waves, up to
  about a second before they are played. So after a power cut the player
  resumes a little before the last journalled path. Some strokes are drawn
  twice; that is accepted (a doubled line, not a gap).

**Scheduler.** Live mode (draw, cap, park, advance), gallery mode (rewind
to an earlier mark, show), quiet hours. It needs the right time, and the
Pi has no battery clock: it does not draw until the clock is synchronised
over the network (§12).

**Player.**
- Streams records to the bridge in chunks, never holding a whole drawing
  in memory: retraject's `BridgeClient` takes an array of the whole
  drawing, which would not fit for 7.6 million records. The benchmark's
  Rust client used 0.8 % of the CPU at 5,000 records/s.
- **When a run fails** (underrun, fault, lost connection), it writes what
  happened to the journal, homes and resumes from the last confirmed path,
  the same way as after a power cut. After three failures in one drawing
  it parks, stops the schedule and shows "needs attention" on the Now
  screen.

**Sharing the core.**
- The systemd units set priorities: the bridge at real-time priority
  (`CPUSchedulingPolicy=fifo`, priority 50; S4a showed the need, see §7),
  the frame service at Nice 5, and engine work in a thread at nice 19.
  The kernel's real-time limit (95 % of each second) leaves the rest of
  the system room even if the bridge misbehaves.
- Engine work (checking, planning and, if stored, encoding the next
  picture) runs between drawings. While a drawing plays, an upload is
  stored and answered "accepted, check pending"; files over 1 MB are
  served at a limited rate.

**API.** HTTP with JSON, plus one WebSocket for live status:

| Call | What it does |
|---|---|
| `GET /api/status` | the mode, what is on the wall, the drawing's progress, the next picture and when |
| `GET /api/profile` | the frame profile pictures are checked against |
| `GET`, `POST /api/pictures` | list pictures; add one (recipe, paths, thumbnail) |
| `POST /api/queue` | queue, reorder or remove pictures |
| `POST /api/control/…` | pen up or down, jog, home, park, paper advance, e-stop |
| `GET /api/journal?since=` | the log |
| `GET`, `PUT /api/settings` | calibration, speeds, schedule, quiet hours |
| `WS /api/live` | pen position, progress and journal events as they happen |

- Calls that change anything accept only `application/json` or
  `application/octet-stream` bodies, never form types: a picture's recipe
  goes as JSON, its paths and thumbnail as binary. If a request carries
  an `Origin` header, it must match the request's host, so other web pages
  open on the home network cannot drive the frame; requests without one
  (the later mobile app) are accepted. The WebSocket applies the same rule.
- The API is the contract a later mobile app uses too.
- The app's files are served by the same service, built by Vite on the
  Mac.

**Building and installing.** Cross-compiled on the Mac with
`cargo zigbuild --target arm-unknown-linux-gnueabihf.2.36`, copied to the
Pi, run by a systemd unit. Installing the unit waits for your go-ahead
(S3). Node is no longer on the Pi.

## 6. The app

Phone first, usable on the Mac. TypeScript, Preact and Vite; vitest for
tests. Screens:

- **Now.** The picture on the wall; while drawing, the progress with the
  live pen position drawn on the preview, and the time left; the next
  picture and when; "needs attention" after repeated failures.
- **Studio.** Pick a family, its parameters and a seed; see the picture,
  its budget (drawing time, line length, pen lifts) and the ink preview.
  Add it to the queue, or a whole series for a roll ("Chladni modes,
  climbing, 15 pictures"). Export a picture as SVG, or as G-code for the
  kit's own controller.
- **Import.** Drop an SVG, a CAD file or a photo. Photos get a style, a
  budget in minutes and a subject mask; CAD files get a view (for 3D),
  layers to pens and a fit.
- **Queue and schedule.** The order, live or gallery mode, quiet hours.
- **Gallery.** The roll so far, each picture with its recipe; bring one
  back into view.
- **Controls.** Pen, jog, home, park, paper, e-stop, and calibration:
  steps per mm, pen heights, speeds.
- **Journal.** The log.

Only the Studio and Import need the engine. The Pi serves each picture's
thumbnail and the live pen position, so Now, Queue, Gallery, Controls and
Journal work without WebAssembly, for example on a phone in Lockdown Mode,
which reportedly blocks it. Your phone runs WebAssembly (probe,
2026-12-04).

The engine and the importers run in one Web Worker, with resumable jobs
(§3) and previews every 30–50 ms. The digital twin (below) draws the plan
with its real timing.
The core app's files stay small; the importers' libraries and the ML
helpers load only when used.

**HTTPS on the LAN, from the start** (decided 2026-12-04). Plain http is
not a secure context, and a browser probe on your phone (iOS 27.2,
Safari and Chrome alike, since both use WebKit; `bench/https-probe/`)
measured what that costs:

| Over plain http the phone has no… | over HTTPS it has |
|---|---|
| threads (SharedArrayBuffer, shared WebAssembly memory) | yes, with the cross-origin isolation headers |
| WebGPU | yes, an Apple GPU adapter |
| service worker (offline app) | yes |
| `crypto.subtle`, `crypto.randomUUID` | yes |
| private file system, clipboard, share sheet, screen wake lock | yes |

WebAssembly with SIMD, Web Workers and IndexedDB work either way;
persistent storage was refused in both (it may be granted to the
home-screen app). How it works:
- **Names in a domain of your own**, at Cloudflare: `frame.lp.<domain>`
  and `mac.lp.<domain>` point to the Pi's and the Mac's fixed LAN
  addresses (static leases on the router). The router's own resolver
  can hold the same names, so they work when the internet is down.
- **One wildcard certificate**, `*.lp.<domain>`, from Let's Encrypt
  through the DNS challenge, so Let's Encrypt never has to reach the Pi.
  lego obtains it on the Mac with a Cloudflare token limited to that zone
  and kept in the Mac's Keychain; the Mac copies it to the Pi. The Pi
  renews by itself only once it must run without the Mac (S8).
- **The service serves `https://` and `wss://` itself** (rustls), sends
  the cross-origin isolation headers, shows the certificate's expiry and
  warns two weeks ahead. Plain http stays as a fallback without the
  secure-context features.
- **The Mac's dev server uses the same certificate**, so acceptance tests
  load the app from `https://mac.lp.<domain>`, exactly as the frame will
  serve it.

**The studio without the Pi.** Because it needs no Pi, the studio can also
be published on GitHub Pages, as retraject is, to design pictures anywhere
and export them as files. An https page on the internet could reach the
Pi's API only through the browsers' new local-network permission, which
is untested; until then those files are uploaded from the Pi's own app.

**The digital twin** (to include; added 2026-12-11, details later). As
retraject's pages show its robot, the app shows the frame: the plotter
with its motors, axes, belts, carriage and pen lift. It previews what will
be drawn in light grey, then draws it with full motion, the motors and the
carriage moving at the plan's real timing, each line turning solid black
as the pen draws it, with a light/dark-mode toggle. The preview matches
the drawing exactly because the twin plays the plan and step records the
Pi will play: the same engine on the same frozen paths under the frame's
profile (§2, §5), not the ideal lines; without the Pi it plays the
built-in default profile. It replaces the "virtual plotter" first
planned and starts from retraject's scene and chart code (§10).

**The story, on GitHub Pages** (to include; added 2026-12-11, details
later). As retraject tells its 1997-to-2026 arc as an interactive article
on its site (<https://jkulcsar.github.io/retraject/>), the Living Picture
gets a story of its own, with figures computed live by the engine and the
twin, published from this repository next to the studio. When it is
built: GitHub Pages can't send the cross-origin isolation headers, which
the engine check expects and threads would need (a service-worker shim
can add them); the deploy needs the CI of S1 item 1; and a published
build carries the Hershey font's acknowledgements
(`crates/engine/src/caption/NOTICE.md`).

**Later, on the same API:** the mobile app (S8). A first step costs
nothing: the web app added to the phone's home screen.

## 7. The bridge, version 2

The plotter needs four things the bench bridge lacks:

1. **Pen events in the timeline.** A record is four bytes (time, step mask,
   direction mask) with no room for a pen event, and `gpioServo` acts when
   it is called, which in the bridge's single loop can be hundreds of
   milliseconds late. So protocol version 2 adds a pen record. The motion
   is at rest at every pen event, so the bridge ends the wave there, sets
   the servo through `gpioServo` on GPIO 12 (not hardware PWM, which would
   cancel the running step waves), waits the settle time itself, switches
   the servo pulse off (if the pen holds its height unpowered against the
   Phase 3 spring), and only then starts the next wave. Step timing stays
   exact; the settle time is a minimum. The budget is then the records'
   time plus a time per lift: the bridge's overhead, measured in S4a, and
   the settle time, set on the kit in S5. Together they replace the 0.24 s
   placeholder (§9); a photo sketch has thousands of lifts.
2. **Drivers held on for a whole drawing.** Version 1 switches the drivers
   off after every run by default (`disable_when_idle`), and always after
   an e-stop, an underrun, a fault or a dropped connection. Upright, a
   CoreXY with limp motors lets the carriage drop, possibly with the pen
   down. Version 2 keeps them on from the first to the last run of a
   drawing. On a lost connection it lets the waves already queued play
   out (at most about a second), so the counts stay exact; on an underrun
   or a fault it stops. Either way it then lifts the pen and holds the
   drivers until the service parks the carriage or a timeout passes. Only
   an e-stop releases them at once.
3. **Moves that stop on a sensor.** Homing on the hall sensors, and
   advancing the paper to the next margin mark (hardware Phase 1B: advance
   by steps, read the sensor, creep onto a mark's edge, always from the
   same direction). Sensor moves run in short waves of about 10 ms and
   approach the sensor twice, the second time slowly, so the stop position
   is known to within one short wave.
4. **Sensor reads.** The tilt sensor (an ADXL345 on I2C), and the pen rack's
   slot sensors in Phase 6.

**Versions.** The HELLO a host receives on connecting stays the 9-byte
version-1 frame. A version-2 host then sends one new frame, and the bridge
answers with its version-2 abilities; a version-1 bridge answers "bad
frame", which tells the service it is talking to an old bridge. Without
that frame the bridge accepts only version-1 frames, so retraject's bench
page still works while the frame service is disconnected (the bridge
serves one host at a time) and the bridge is set to listen on the LAN.
S4a's gate checks this against retraject's own version-1 tests (§10).

**In the frame the bridge listens on 127.0.0.1 only**, so nothing on the
WiFi can send step records past the service; the LAN setting remains for
the bench.

**Version 2 is written in Rust** (decided 2026-12-04). The record-rate
test (S4a, 2026-12-04, the whole 42-minute drawing at 1/8 microsteps,
HTTPS status requests every second and 5 MB transfers every 5 minutes):
- At normal priority (the service at nice 10), the Python bridge built
  waves in 39 % of their play time on average, but near 100 % in the
  fastest stretches, where waves hit the 3,600-pulse cap at about 400 ms.
  81 of 5,180 hand-overs came with under 100 ms of motion queued, and in
  24 the queue had already run dry: the motors stopped for up to 0.2 s.
  Only 5 of the 81 coincided with a transfer.
- With the bridge at real-time priority (SCHED_FIFO 50) and everything
  else unchanged: from the switch on, no hand-over under 100 ms, the least
  motion queued 62 ms (in the minutes before the switch), the busiest wave
  built in 84 % of its play time, 28 % on average. Status requests got no
  slower (0.36 s on average, with a TLS handshake each).
- Version 1 notices none of these stops; its step counts still read
  "exact".

Real-time priority is what made the difference, and the bridge gets it
whatever its language. Rust then turns an 84 % peak into a wide margin,
which pen events, sensor moves and a slower SD card will need. The Rust
bridge keeps the protocol, builds the waves in Rust, and reports every
hand-over that comes after the queue ran dry. Whether it talks to pigpiod over its
socket, as the Python bridge does, or links pigpio's C library directly
is decided in S4a. The Python bridge serves the bench until the Rust one
passes the same tests.

## 8. GPUs

From [`gpu-acceleration.md`](docs/research/gpu-acceleration.md):

- **The Pi 1's GPU: no.** Under the Pi's current graphics driver there is no
  supported way to run compute on its VideoCore IV; it rounds differently
  from the CPU; it can write anywhere in memory next to pigpio; and the
  Pi's work is not parallel anyway. (Not from the report: the Pi's MPEG-2
  and VC-1 licence keys only unlock hardware video decoding, not compute.)
- **The browser's GPU: later, if a measurement asks for it.** On the Mac,
  WebGPU measured 14–100× faster than WebAssembly for chained image filters
  and particle flows (a single Sobel pass only about 2×). For stippling the
  gain is an estimate, and for ML models a published 4–19× on other
  hardware. Your phone offers a WebGPU adapter over HTTPS (probe,
  2026-12-04); no speed has been measured on it yet. WebGPU is not
  bit-reproducible, which is fine for steps whose output is frozen as
  paths.
- **Rule:** if WebAssembly, with SIMD where it helps, keeps each
  interactive step under about 100 ms on your phone, no GPU stage. A step
  that misses tries threads first, then WebGPU; HTTPS gives both.

## 9. The Pi 1's limits, in numbers

**Measured** (`bench/runtime`, 2026-12-03; Node 22 against Rust, warm):

| Task | Node 22 | Rust |
|---|---|---|
| Start the service to its first answer | 8.9 s | 0.05 s |
| Memory after 6,000 status requests | 56 MB (48 MB at start) | 2.6 MB |
| Rebuild state from a 100,000-line journal | 9.8 s | 2.4 s |
| Plan a 75 m drawing | 1.2 s | 0.15 s |
| Encode it: 7.6 million records | 19.7 s | 7.3 s |
| CPU while streaming 5,000 records/s to a mock bridge | 19 % | 0.8 % |

**Step records: the first thing to measure.**
- One motor at 6,000 records/s took 79–92 % of each wave's play time to
  build the next wave (bench, 2026-12-03): about the limit. The bridge
  counts anything above about 50 % as close to underrunning.
- 5,000 records/s is a working figure derived from that, not yet tested
  with two motors or with the frame service running.
- In CoreXY the motors' steps rarely coincide, so the records add up to as
  much as 2·k·v, with k in steps per mm. With a GT2 belt on 20-tooth
  pulleys (40 mm per motor turn; to be confirmed on the kit), at 1/8
  microsteps k = 40, a step of 0.025 mm:
  - pen down at 50 mm/s needs 4,000 records/s; by linear scaling that is
    already 53–61 % of the core;
  - pen up is held to about 60 mm/s (4,800 records/s), not the 200 mm/s of
    `LIVING_PICTURE.md`, which would need 16,000.
- The TMC2209 drivers smooth any setting to 256 microsteps internally, so
  1/8 stays smooth and quiet on them.
- So the record-rate test (S4a) comes first, in parallel with S1. It sets
  both speeds, or brings a Rust or C wave builder forward, or, as a
  fallback, a newer Pi.

**Speeds for budgets** until the kit is measured: pen down 50 mm/s at
200 mm/s², pen up 60 mm/s at 400 mm/s², 0.24 s per pen lift (a
placeholder). Short strokes never reach 50 mm/s: 12.5 mm of accelerating
and braking come first.

**CPU.** At its limit the bridge uses most of the single core. Engine work
runs between drawings; the one possible exception is encoding while
playing, at about 0.3 % of the core.

**Memory.** 426 MB, of which 118 MB were in use with pigpiod and the bridge.

**Clock.** The Pi has no battery clock. After a power cut it learns the
time only over the network (§12).

## 10. What comes from retraject

Copied at retraject b1ed0bf; the details are in
[`FROM_RETRAJECT.md`](FROM_RETRAJECT.md).

| From retraject | Used for | How |
|---|---|---|
| `src/trajectory/`, `src/stepper/`, `src/planner/path.ts` | speed profiles, step times | copied with their tests. The trapezoidal law's tests give golden values for rest-to-rest moves (pen-up travel). The look-ahead part has no reference in retraject: its twin is `bench/runtime/ts/plan.ts`, and its first golden values are the benchmark's plan checksums (total time 2515.9219015445515 s, sum of peak speeds 2640290.0209188787) |
| `src/hardware/` | records, the encoder's merge, the bridge protocol | copied with their tests: the test vectors for the Rust encoder and protocol |
| `pi/bridge/` | the executor | copied; grows into version 2 |
| `pi/wifi/` | the WiFi watchdog and network tests | copied; since 2026-12-12 the only copy, as retraject removed its own |
| `prototypes/generators/` | the generators, composer and ink preview | ported to Rust in S1, with tests against the prototype. The prototype itself moved here on 2026-12-12 and is kept unchanged as the tests' reference |
| `src/charts.ts`, `src/scene/` | the digital twin (§6), speed charts | as needed |

The TypeScript copies are deleted together in S4b, once the Rust encoder
and player pass their gates: the encoder and its tests import the
planner's modules. Before they go, the version-1 byte vectors of
`src/hardware/protocol.test.ts` move into the Rust bridge's tests, so
the version-1 check of S4a's gate outlives them. `bench/runtime` stays
as a frozen record, with its own copy of what it imports.

Copied rather than shared: retraject is finished, and copying means
neither project's code has to follow the other's. **The one contract is
the bridge protocol's version 1** (decided 2026-12-12). Retraject owns
it: its Python `pi/bridge/` and its `src/hardware/` are the frozen
reference, installable from retraject alone, and its robot page needs
nothing from here. This repository's bridge, Python now and Rust later,
grows version 2 (§7) and must still serve a host that never sends the
version-2 frame. S4a's gate makes that a check, against retraject's own
version-1 tests and its stop behaviour
([`PROTOCOL.md`](https://github.com/jkulcsar/retraject/blob/master/pi/bridge/PROTOCOL.md)).

*For later (noted 2026-12-12): a third public repository* for the bridge
and its protocol, which both projects would pin. Not now: it would be a
third repository to version and release, retraject's site would depend
on it, and this bridge is to be rewritten in Rust (§7), with version-2
features retraject's demo doesn't need. It becomes worth it once both
projects change the same code: when the digital twin (§6) starts from
retraject's scene and chart code and the two copies have to stay in
step, or when a "Retraject's own" picture family (`LIVING_PICTURE.md`
§5) needs retraject's kinematics. Question 25 keeps it open.

## 11. Phases

The software track runs alongside the hardware phases of
`LIVING_PICTURE.md`. S0 to S4 need no plotter, so they fill the wait for
the kit. S4a needs nothing from S1–S3 and runs in parallel with them as
soon as the bench Pi is on. Every phase ends with a gate.

### S0: the foundation (done, 2026-12-03)

The repository, the modules copied from retraject with their 120 tests, the
runtime benchmark on the Pi 1, and the research reports (the raster-to-line
report followed on 2026-12-04). **Gate met:** the copied tests pass, and the
Pi 1's numbers decided Rust.

### S1: the engine and the studio

1. The Cargo workspace (`engine`, `engine-wasm`, `frame` as a stub, `lp`),
   the app's skeleton (Vite, Preact, the Web Worker), and one command that
   runs every test: Rust, the golden test through WebAssembly, vitest and
   the type check. CI once the repository is on GitHub. *(Done; `npm test`
   also builds the app and runs the bridge's Python tests. CI since
   2026-12-16: `.github/workflows/test.yml` runs `npm test` on GitHub on
   every push to master and on every pull request. Its first run passed in
   about 2 minutes, and the golden test agreed natively on x86_64 Linux
   too, a fifth target.)*
2. Through `engine-wasm`, from the Web Worker: one call that passes buffers
   in and out, and one resumable job that is cancelled. *(Done: ABI 1, now 3,
   in `crates/engine-wasm/src/lib.rs`, the worker in `app/src/worker.ts`.)*
3. Paths, the composer, order, captions, the motion planner with the
   budget, and the ink preview (with assumed constants until the first
   scan). *(Done: engine 0.2.0 and ABI 2, its modules listed in
   `crates/engine/README.md`; the golden test's picture agrees on the four
   targets.)*
4. One generator family end to end, then the other six. *(Begun: Chladni
   figures, engine 0.3.0 and ABI 3. At the prototype's area its lines
   equal the prototype's to the micrometre, so its gate tolerance is 0; its
   three golden pictures agree on the four targets, none with a 5 mm cell
   over the cap; on the phone the first preview takes 22 ms and the full
   picture 63 ms. Its defaults draw in 12.2 minutes (12.8 with the page's
   caption), short of §4.1's 40, and aren't re-tuned yet. The other six families follow.)*
5. The Studio screen, SVG import and SVG export.
6. Housekeeping: once the repository is on GitHub, retraject's
   `LIVING_PICTURE_SOFTWARE.md` becomes a pointer here, and
   `LIVING_PICTURE.md` §5 and §9 are updated (generators in Rust, the
   engine on both sides). *(Done, 2026-12-11: retraject keeps the draft
   at `b1ed0bf`; the decision is now a row of `LIVING_PICTURE.md` §2,
   and §9 no longer lists it as open. On 2026-12-12 retraject handed
   over the rest: the generator prototype and `MECHANICS.md` moved here
   (`prototypes/generators/`, `docs/research/plotterxy-mechanics.md`),
   its two pointer files and its `pi/wifi/` went, and a section of its
   README links here instead.)*

**Gate:**
- The golden test (the maths probe, the generator families, each
  resumable job at two step sizes) agrees on the Mac (native), in V8, in
  Safari on your phone and on arm32v6-01.
- Run at the prototype's area (460 × 330 mm with an 8 mm margin; sweeps
  350 × 330 mm) and with its mulberry32, every family reproduces the
  prototype's polylines from the same seeds, within a tolerance set per
  family from the first run (the prototype uses JavaScript's maths).
  Drawing times are not compared.
- The planner's invariant tests pass; no 5 mm cell is over the cap in any
  golden picture; an SVG test file with transforms and units lands within
  0.1 mm.
- The studio runs on your phone, loaded over HTTPS from
  `https://mac.lp.<domain>`. For each family the time to the first preview and to the full
  picture is recorded there.

### S2: photos and CAD

1. Photo preparation without ML helpers, and the budget-calibrated
   sketcher with its budget in minutes; the Cooper-mode check, on screen.
2. The viewing-distance score and structure steering, if the gate's
   portrait shows overshoot or pupils drawn over and over.
3. DXF and STL import; a dropped `.dwg` explains the conversion.
4. The Import screen; G-code export for the kit's own controller.

**Gate:**
- The golden test, extended with the sketcher, still agrees on the four
  targets.
- A portrait and an animal photo each become a picture within its budget
  (planned time within about 10 %) and the ink cap, with its preview, on
  the phone (or on the Mac, if question 10 says so), over HTTPS.
- Your sample CAD files import correctly; DXF imports match ezdxf's output.
  If the samples include a DWG, one goes through conversion and import.

**First ink on paper**, if the kit has arrived: it draws as delivered,
with its own controller, without the Pi. The ink test sheet (about 11 m of
line, 4 minutes: tone ramps, stacked passes, a dot grid) and two budgeted
sketches, a portrait and an animal, are drawn and scanned. The scans give
the first fit of the ink preview and check the cap. This needs neither S3
nor S4.

S2 and S3 can swap. Photos first, because their look is the biggest
unknown.

### S3: the frame service and the app on the Pi

1. The store, the journal with its snapshots, the picture checks, the
   profile and the API, in Rust; the priorities of the systemd units.
2. The Now, Queue and Journal screens.
3. The service installed on the bench Pi, serving the app.

**Gate:**
- From the phone, open `https://frame.lp.<domain>/` (`.local` names don't
  resolve over the Pis' WiFi adapters), make a picture and send it to the
  queue.
- Pull the power plug five times, once during an upload. After each
  reboot, the queue and the journal are intact. State is restored from a
  snapshot plus the journal after it, tested with the benchmark's
  100,000-line journal.
- A cut-off file and an oversize upload are refused on upload; an
  out-of-bounds and an over-cap picture are marked "does not fit" with
  the reason, and never drawn.

### S4a: bridge version 2 on the bench (in parallel with S1)

1. **The record-rate test, first.** The benchmark's 42-minute records file
   is played through the real bridge by the Rust stream client, on two
   motors at 1/8 microsteps, while a small web server on the Pi's LAN
   address answers a status request once a second and serves one large
   file and receives one 5 MB upload written to the SD card. Pass: no
   underrun, exact step counts, and at every wave hand-over at least
   100 ms of motion still queued (proposed). The bridge's "busiest wave"
   share, proposed first, misleads: a short wave inflates it without any
   risk. `bench/runtime/record_rate.sh` runs the test; the first results
   (2026-12-04) are in §7: the Python bridge passes at real-time priority,
   with 84 % at its busiest wave, and fails without it.
2. Protocol version 2, in Rust: pen records, drivers held on, the failure
   behaviour, moves that stop on a sensor, the paper commands of hardware
   Phase 1B, and the version handshake.

**Gate:**
- The microstepping and both speeds are chosen, and the Rust bridge
  passes the record-rate test.
- Pen events on GPIO 12, timed with pigpio's edge timestamps over 1,000
  lifts: no step between a pen command and the end of its settle time; the
  bridge's overhead per lift is measured.
- A move stops on a sensor edge (a magnet past a hall sensor, or the
  TCRT5000 over a drawn mark) and reports its step count.
- With the host killed mid-run, and with a forced underrun: the pen lifts
  and the drivers stay on.
- **Version 1 still holds** (§10). Without the version-2 frame, the bridge
  passes retraject's version-1 checks: the byte vectors of retraject's
  [`src/hardware/protocol.test.ts`](https://github.com/jkulcsar/retraject/blob/master/src/hardware/protocol.test.ts),
  `send_move.py`'s quintic run, one run from retraject's robot page, and
  version 1's stop behaviour: the drivers off after a completed run
  (`disable_when_idle`, on by default), and `ESTOP` or a closed socket
  stopping the wave at once, drivers off
  ([`PROTOCOL.md`](https://github.com/jkulcsar/retraject/blob/master/pi/bridge/PROTOCOL.md)).

This also serves hardware Phase 1B, the paper rig, which needs the
sensor-stopped paper moves before the plotter arrives.

### S4b: motion from the service (after S1 and S3)

1. The encoder and the player in Rust, streaming in chunks; record files
   or encoding while playing; the player's failure path: home with a
   sensor move (S4a), then resume from the last confirmed path.
2. The encoder's invariant tests, and the player tested end to end against
   `bridge.py --fake` on the Mac, including an underrun and a cut
   connection.
3. The digital twin in the app (§6).

**Gate:**
- A studio picture "drawn in the air" on the bench: motors X and Y stand in
  for A and B, every step count matches the plan, and the digital
  twin's trace matches the picture.
- The frame service is killed mid-run and an underrun is forced: the pen
  lifts, the drivers stay on, and the restarted service writes what
  happened to the journal. Resuming after homing works with a stand-in
  sensor on the bench.

### When the Pis swap roles

arm32v6-01, the shield and its drivers go into the frame, and retraject's
bench moves to arm32v6-02 (question 22). It has to be done before step 5
of hardware Phase 2 (`LIVING_PICTURE.md`). Step 1 below can go into
retraject's order, and steps 2 and 3 come any time before the swap. The Pis
change only once the new shield and drivers are in and you say go.
Retraject's half is in its
[`HARDWARE.md`](https://github.com/jkulcsar/retraject/blob/master/HARDWARE.md#83-moving-the-bench-to-the-second-pi)
§8.3.

**Before the swap:**

1. [ ] Order the frame's own parts. The 12 V / 1.5 A supply and its jack
   adapter stay with retraject, and the frame uses the kit's 12 V / 2 A
   supply (decided 2026-12-12). So the frame needs a jack adapter that
   fits the kit's plug, and three more microstep caps: its shield has one
   per driver, and 1/8 steps take two. The one set of jumper wires is
   enough for both shields: each takes nine F/F wires, and the set has
   twenty.
2. [ ] Run the tests that need a turning motor while the bench's motors
   are still here: hardware Phase 1C's noise baseline, and the gates of
   S4a and S4b. What isn't done by then runs on the kit's two motors
   instead. Step counts alone can be checked with the 12 V off.
3. [ ] Give this repository's bridge its own names: the service
   `lp-bridge`, the folder `/opt/lp-bridge`, the settings
   `/etc/lp-bridge.toml`. They are in `pi/bridge/` (`install.sh`, the
   unit file, `config.example.toml`, `bridge.py`, `README.md`). Make
   127.0.0.1 the default host in `config.example.toml` and in
   `bridge.py`: it is the whole LAN now, and `install.sh` starts the
   service at once. `bench/runtime/record_rate.sh` uses the installed
   settings file and asks for the old service; let it copy
   `config.example.toml` along and use that. `install.sh` must refuse to
   run on a Pi where `retraject-bridge` is still enabled: each bridge
   takes over the same pins and clears the other's waves when it starts.
   If the Rust bridge has passed S4a by then, it gets these names and the
   Python one is never installed.

**On arm32v6-01, after steps 1 to 6 of retraject's half,** so its demo
always has a bench that works:

4. [ ] With the 12 V off, retire retraject's bridge:
   `sudo systemctl disable --now retraject-bridge`. Then delete its unit
   file in `/etc/systemd/system/`, `/opt/retraject-bridge`,
   `/etc/retraject-bridge.toml` and the copy of its source in the home
   folder, and run `sudo systemctl daemon-reload`. `pigpiod` stays: this
   repository's bridge uses it too.
5. [ ] Install this repository's bridge, listening on 127.0.0.1 only
   (§7). Still with the 12 V off, `send_move.py` on the Pi says `MATCH`
   for every axis. For a test from the Mac, set `host` in
   `/etc/lp-bridge.toml` to `0.0.0.0` and run
   `sudo systemctl restart lp-bridge`; set it back afterwards.
6. [ ] Shut the Pi down, then go on with step 5 of hardware Phase 2. The
   drivers' current and the microstep caps are still the bench's
   (`LIVING_PICTURE.md` §6.3).

**Afterwards, in the text:**

7. [ ] "The bench Pi" here means arm32v6-01 until the swap, and
   retraject's Pi after it. Say "the frame's Pi" instead, and describe
   its new services: `README.md`, `CLAUDE.md`, `pi/bridge/README.md`,
   `FROM_RETRAJECT.md`, §2 and §7 of this plan, the start of §11, S1 to
   S4b, decision 3, and §1 and Phase 2 of `LIVING_PICTURE.md`; also
   `src/hardware/README.md` and the comment in `bridge.live.test.ts`,
   unless S4b has deleted them. The owner's own notes on the two Pis need
   the same.

**Gate:** retraject's robot page runs a taught path on arm32v6-02 and
says `MATCH` for all three motors; arm32v6-01 runs one bridge, this
repository's; and the robot page can't connect to arm32v6-01.

### S5: on the kit (hardware Phases 2 and 3)

1. Calibration: steps per mm, squareness, pen heights.
2. Homing on the kit's hall sensors, and the Controls screen.
3. The tilt sensor, read over I2C, picks the park border and the pen
   preload.
4. The ink test sheet again, drawn by the converted machine upright. Its
   scan refits the ink preview; its stacked passes check the caps from the
   hardware plan's stack test; a series of strokes begun after different
   settle times shows the shortest that marks cleanly.
5. The first photo drawings from the Pi, compared with their previews.

**Gate:** the hardware Phase 2 gate (a square drawn ten times, under
0.3 mm spread), driven from the app; and a photo drawing that matches its
preview.

### S6: the living cycle (hardware Phase 4)

1. The scheduler with live and gallery modes and quiet hours.
2. The paper advance with its margin marks.
3. Resuming after a power cut mid-drawing, verified on the kit.
4. The Gallery screen.

**Gate:** the hardware Phase 4 gate: ten pictures on the schedule,
replayed in order within 1 mm, with a power cut in the middle.

### S7: colours (hardware Phase 6)

Layers by pen, the pick, verify, draw, return sequence, and colour photos:
a black-led sketch over sparse colour layers, unmixed from the photo.

**Gate:** the hardware Phase 6 gate.

### S8: autonomy and reach

1. A curator on the Pi generates series for a roll without the app.
2. The mobile app: the web app wrapped as a native app, unless the
   importers are ported.
3. A WebGPU stage, if the phone measurements of S1 and S2 call for one.

### Later, when a real file or photo asks for it

- Photo styles 3–5 of §4.3. Gate: one photo in each style within budget,
  compared with its preview on paper.
- The ML helpers: tap-to-mask and face landmarks.
- OBJ, 3MF, HP-GL, G-code import, PDF and AI; STEP if you use parametric
  CAD; acadrust tried on your DWG files if DWG arrives often.

## 12. Risks

| Risk | Retired by |
|---|---|
| The Pi 1 cannot play CoreXY at the planned speeds, even pen down | S4a's record-rate test, first; 1/8 microsteps; waves built in Rust or C; slower travel; a newer Pi |
| pigpio stops building: it is no longer maintained (last release v79), is not in Raspberry Pi OS Trixie's archive, and does not support the Pi 5 | v79 builds from source on arm32v6-01 and passed its self-test there (2026-11-08; the steps are in `pi/bridge/README.md`). If that ends, a Raspberry Pi Pico plays the steps instead (retraject's [`HARDWARE.md`](https://github.com/jkulcsar/retraject/blob/master/HARDWARE.md) §4.2). "A newer Pi" as a fallback means one that pigpio supports, so not a Pi 5 |
| A run fails mid-drawing (underrun, service crash, lost connection) and the carriage drops | bridge version 2 holds the drivers and lifts the pen; the player re-homes and resumes; "needs attention" after three failures; the S4a and S4b gates |
| Photo drawings look worse on paper than on screen | the first ink on paper after S2, with the kit as delivered; a preview fitted from scans |
| Photo darks stay grey under the ink cap | a broader pen for the darks, the ballpoint if its cap allows, or accepting softer greys (question 5) |
| Photo drawings take too long: short strokes average 16–22 mm/s, and each pen lift costs time | budgets in minutes from the real planner; the lift time measured in S4a and S5; chaining and pen-down links; longer strokes |
| Generator budgets come out longer than the hardware plan's | defaults re-tuned to the real planner's minutes in S1 |
| Portraits: strokes pile up on pupils, links slash across faces | highlight masks, the viewing-distance score, face landmarks later |
| GPL-3.0 code creeps in | the licence decided before the sketcher is written; the clean-room procedure |
| WebAssembly and the Pi disagree by a bit | `libm`, integers, the golden test on all four targets; frozen paths make the Pi immune anyway |
| A phone in Lockdown Mode reportedly blocks WebAssembly | yours runs it (probe, 2026-12-04); the remote-control screens work without it anyway |
| Phones are slower than estimated | the studio measured on your phone in S1, before choosing ML helpers |
| The certificate expires, or the internet is down | the Mac renews it about a month before expiry, which leaves weeks to notice a failed renewal; the app warns two weeks ahead; the router's resolver keeps the names working offline; plain http as the last fallback |
| CAD files: text looks different, hatches explode, units are missing, paper-space drawings import empty | Hershey text, capped hatches with a warning, asking for units, reporting an empty model space, your sample files |
| Young import dependencies (three-edge-projection, acadrust) | a benchmark before relying on them; our own hidden-line pass as fallback |
| ODA File Converter is free for non-commercial use only, and its terms can change on 30 days' notice | DXF, SVG or PDF exported by the source program first; acadrust if DWG in the app becomes essential |
| The journal grows without bound and slows every boot | snapshots at the end of every drawing; the S3 gate |
| A wrong clock after a power cut with no network | no drawing until the time is synchronised; if that proves too fragile, a battery clock module (DS3231) on the I2C bus the tilt sensor uses |
| SD card wear or corruption | few synced writes, snapshots written atomically, encoding while playing if S4b chooses it, an export of the store from the app |
| Anyone on the WiFi can drive the frame | acceptable at home; the bridge reachable only from the Pi itself; the API refuses requests from other web pages; a PIN for the controls later if wanted |

## 13. Decisions

**Made (2026-12-03):**
1. A new repository, `living-picture`, with retraject's modules copied in.
   On GitHub since 2026-12-11, public the same day.
2. Preact for the app's screens.
3. Develop on arm32v6-01 until the kit arrives.
4. Rust for the frame service, after the benchmark. Node was removed from
   the Pi.
5. One calculation library in Rust: WebAssembly in the browser for the
   preview, native on the Pi.
6. The bridge is rewritten in Rust (2026-12-04), after the record-rate
   test's first runs (§7); the Python bridge serves the bench until then.
7. HTTPS on the LAN from the start (2026-12-04): names under `lp.<domain>`
   at Cloudflare, a Let's Encrypt wildcard certificate through the DNS
   challenge (§6).
8. Copies, with the bridge protocol's version 1 as the one contract
   between the projects (2026-12-12, §10): retraject owns version 1, and
   this repository's bridge keeps it while it grows version 2.
9. Each project has its own motors, CNC shield and drivers (2026-12-12):
   arm32v6-01 and the bench's shield and drivers go into the frame;
   retraject's bench gets its own on arm32v6-02 (question 22).

**Proposed by this plan (confirm or change):**
1. File importers in TypeScript in the browser; generators, photo
   preparation and the sketcher in the engine (§4). Files can then be
   imported only in a browser.
2. Photo conversion never runs on the Pi (§4.3).
3. Pictures stored as frozen paths in integer micrometres, in a versioned
   format, checked by the Pi against its frame profile (§5).
4. mulberry32 for the generators, so a prototype seed gives the same random
   stream (§3).
5. The motion planner in S1, so budgets are in real minutes from the start.
6. S2 (photos and CAD) before S3 (the service on the Pi); S4a (the bridge
   and the record-rate test) in parallel with S1.
7. SVG and G-code export, so the kit can draw as delivered before the Pi
   drives it (S2).
8. No GPU work now: never on the Pi, and in the browser only if the phone
   measurements ask for it (§8).
9. DWG through ODA File Converter on the Mac, not inside the app (§4.2;
   question 13).

## 14. Questions for you

**Before S1:**
1. **Licence.** Visibility is answered (2026-12-11: public on GitHub,
   §13). There is no licence yet, so others can read the code but not
   reuse it. Under which licence? Will the app, the frames or the drawings
   ever be shared or sold? A GPL-3.0 project may port Cooper's code
   directly and may embed LibreDWG; in a public repository, one ported
   line of it makes the repository GPL-3.0, so this is settled before the
   sketcher is written. Under any other licence the sketcher is written
   clean-room; DWG inside the app stays possible through acadrust
   (MPL-2.0) once it is proven on real files. Selling also bears on ODA
   File Converter's non-commercial terms.
2. ~~**Lockdown Mode.**~~ Answered 2026-12-04: your phone runs
   WebAssembly in Safari and Chrome, so the Studio and Import can run on
   it.
3. **Caption date.** The day the picture was made, or the day it is drawn?

**Before S2, photos:**
4. **Portrait photos.** The frame hangs landscape (420 × 297 mm), as the
   hardware plan has it. Should a portrait-format photo be cropped to
   landscape, or drawn upright at about 210 × 297 mm with empty sides?
5. **Darks.** With the 0.3 mm fineliner under its cap, the darkest tone is
   a mid-grey. Accept it, use a broader pen for the darks, or the ballpoint
   if its stack test allows a higher cap? (The 45 mm cap itself is
   provisional until the hardware plan's 1A stack test.)
6. **Time.** How long may a photo drawing take: 20, 40, 90 minutes? Stoli's
   density would take hours.
7. **Long thin lines.** Stoli's light areas are crossed by long thin lines
   and zigzags, most likely the walk itself running on through light
   areas. Do you want that look? On faces too?
8. **Links.** Between squiggles, lift the pen, or draw a thin connecting
   line where the picture is dark enough? Links save time but add lines
   the photo doesn't have.
9. **Subjects.** Portraits or animals first?
10. **Phone or Mac.** Must photo conversion work on the phone from the
    start, or is the Mac fine at first?
11. **Viewing distance.** From how far will the frame usually be seen? It
    tunes how fine the drawing needs to be.
12. **Photos on the Pi.** The proposal keeps only the drawing, its recipe
    and a thumbnail, not the photo. Agreed?

**Before S2, CAD:**
13. Which programs make your CAD files, and can they export DXF, SVG or
    PDF directly? How often do DWG files reach you, and is converting each
    one on the Mac acceptable?
14. Text: is a single-stroke substitute font acceptable? Hatches: drawn,
    outlined or skipped? Do you need dimensions and paper-space layouts?
15. Should pens follow layers or colours?
16. What should an STL drawing look like: silhouettes, technical views,
    contours or shading? Who picks the view?
17. Do you have STEP models?
18. Fit drawings to A3, or keep true scale when they fit?
19. Can you send 5–10 real files, CAD and photos, to test against?

**Later:**
20. ~~HTTPS on the LAN?~~ Decided 2026-12-04: yes, from the start (§6).
21. When do colour pens matter?
22. ~~When the kit arrives: does arm32v6-01 move into the frame, or does
    arm32v6-02 take over?~~ Answered 2026-12-12: arm32v6-01 moves into
    the frame, with the bench's CNC shield and drivers. Retraject's bench
    moves to arm32v6-02 with a CNC shield and drivers of its own, still to
    buy, and runs retraject's version-1 bridge installed from retraject;
    the three 17HS4401 motors stay with it. Nothing changes on the Pis
    until the new parts are in and you say go. The steps are in §11,
    "When the Pis swap roles".
23. Delete the benchmark copy `~/lp-bench` on the Pi after S4a's
    record-rate test, which uses it?
24. The digital twin stands at S4b item 3, where the virtual plotter was:
    should a first version, of the plan only, come earlier (S1)? And
    which phase takes the story on GitHub Pages (§6)? It needs a public
    build (CI, S1 item 1).
25. A third public repository for the bridge and its protocol, pinned by
    both projects (noted 2026-12-12)? Not now; §10 says when it would
    become worth it.
