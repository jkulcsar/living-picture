# Living Picture

A pen plotter in a picture frame. It hangs on a wall or lies on a desk,
draws a new picture every few hours, keeps every drawing on a paper roll,
and later rolls them back into view one by one. When it isn't drawing, all
you see is the picture.

The frame isn't built yet. The plotter kit arrived on 2026-12-10; so far
the software draws on screen and turns motors on a test bench. This is one
person's project, worked on in the open; nothing is packaged for others
yet.

This repository is its software: the picture engine, the service that runs
the frame on a Raspberry Pi 1, and the app served by the frame. It also
holds the hardware build plan, [`LIVING_PICTURE.md`](LIVING_PICTURE.md),
which moved here on 2026-12-10 from
[retraject](https://github.com/jkulcsar/retraject), where the project grew
out of a 1997 robot trajectory planner.

**Status: S1, the engine and the studio, is under way:** the engine has
the composer, order, captions, the motion planner with the budget and the
ink preview, and the first of seven generator families, Chladni figures,
which the app's page draws end to end. The golden test (the maths, a test
picture, the generator pictures) agrees on its four targets: the Mac, V8,
Safari on the phone and the Pi 1. The plan
is [`PLAN.md`](PLAN.md).

| Where | What |
|---|---|
| [`LIVING_PICTURE.md`](LIVING_PICTURE.md) | the build plan: the plotter kit, the paper roll, the enclosure, phases 0–7 with a test gate each, the GPIO and power plan, shopping by phase, risks, open decisions |
| [`PLAN.md`](PLAN.md) | the software plan: a Rust engine shared by the browser (WebAssembly) and the Pi, the frame service, the app, imports of CAD files and photos, phases S0–S8, risks, open questions |
| [`crates/engine/`](crates/engine/README.md) | the picture engine in Rust, the same bits natively and in WebAssembly, and its golden test |
| [`crates/engine-wasm/`](crates/engine-wasm/src/lib.rs) | the engine's interface for the browser: plain exports, buffers in and out, resumable jobs |
| [`crates/lp/`](crates/lp/src/main.rs) | the engine on the command line; `lp golden` runs the golden test natively, `lp gen chladni` runs a generator and prints its picture's budget |
| [`crates/frame/`](crates/frame/src/main.rs) | the frame service on the Pi (a stub until S3) |
| [`app/`](app/) | the app: Vite, Preact, the engine in a Web Worker; for now one page: Chladni figures from their parameters to the ink preview, and the engine check |
| [`scripts/`](scripts/) | every test in one command, the WebAssembly build, the golden test on the Pi, the report endpoint |
| [`prototypes/generators/`](prototypes/generators/README.md) | the picture-generator prototype in plain JavaScript, moved here from retraject: the reference the engine's generators are tested against |
| [`docs/research/`](docs/research/) | the research behind it: CAD import, photo to plot, raster-to-line algorithms, GPU acceleration, and the parts for building the plotter's mechanics ([PlotteRXY](docs/research/plotterxy-mechanics.md)), the fallback to the bought kit |
| [`bench/runtime/`](bench/runtime/) | TypeScript on Node 22 against Rust on the Pi 1: the benchmark that picked Rust for the frame service |
| [`bench/runtime/results-rate/`](bench/runtime/results-rate/README.md) | the record-rate test: the real bridge feeding two motors while the Pi serves the app |
| [`bench/https-probe/`](bench/https-probe/README.md) | what the phone's browser can use over plain http and over HTTPS |
| [`src/`](src/) | the trajectory, stepper and bridge-client modules, copied from retraject ([`FROM_RETRAJECT.md`](FROM_RETRAJECT.md)) |
| [`pi/bridge/`](pi/bridge/) | the Pi's real-time part: WebSocket in, pigpio step waves out |
| [`pi/wifi/`](pi/wifi/) | the Pi's WiFi watchdog and network tests |

You need Rust 1.100 or newer with the `wasm32-unknown-unknown` target,
clippy and rustfmt; Node 24, which runs the TypeScript scripts directly;
and Python 3 for the bridge's tests (its end-to-end tests also need
Python 3.11 or newer and `websockets`, `pi/bridge/README.md`). Work in a full clone: the golden test
compares `golden.json` across the history, so a shallow clone or a ZIP
download fails it. The Pi build needs the `arm-unknown-linux-gnueabihf`
target, `cargo-zigbuild` and zig.

```sh
npm install
npx playwright install webkit   # once: the browser for the WebKit run
npm test               # every test: Rust, the golden test natively, in V8 and in WebKit, vitest, types, the build, the bridge
npm run golden:pi      # the golden test on a Raspberry Pi 1 over ssh: scripts/golden-pi.sh [host], default arm32v6-01, the bench Pi
npm run golden:webkit  # the golden test and the Chladni smoke test in Playwright's WebKit (also part of npm test)
npm run dev            # the app at http://localhost:5173/; with the owner's LAN certificate at https://mac.lp.<domain>/
npm run serve          # the production build, the same way; /#golden runs the engine check, /#chladni draws and times Chladni's defaults
```

Rust lives in `~/.cargo/bin`; the scripts put it on the PATH themselves.

`<domain>` stands for a domain of the owner's that is kept out of this
repository.

## Licence

None yet: you may read the code, but not reuse it. Which licence it gets
is an open question ([`PLAN.md`](PLAN.md) §14, question 1), to be decided
before the photo sketcher is written.

## AI assistance

This project is written with [Claude Code](https://claude.com/claude-code):
the plans, the research, most of the code and the documentation are
produced with Anthropic's Claude Opus 5.5, with reviews and cross-checks
by Claude Fable, in this repository since December 2026 (the build plan
began in retraject in November 2026). Direction, review and final
decisions are human. Commits carry a `Co-Authored-By` line, and
[`CLAUDE.md`](CLAUDE.md) holds the notes the sessions work from.
