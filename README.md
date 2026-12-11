# Living Picture

A pen plotter in a picture frame. It hangs on a wall or lies on a desk,
draws a new picture every few hours, keeps every drawing on a paper roll,
and later rolls them back into view one by one. When it isn't drawing, all
you see is the picture.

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
| [`docs/research/`](docs/research/) | the research behind it: CAD import, photo to plot, raster-to-line algorithms, GPU acceleration, where to host the domain for HTTPS |
| [`bench/runtime/`](bench/runtime/) | TypeScript on Node 22 against Rust on the Pi 1: the benchmark that picked Rust for the frame service |
| [`bench/runtime/results-rate/`](bench/runtime/results-rate/README.md) | the record-rate test: the real bridge feeding two motors while the Pi serves the app |
| [`bench/https-probe/`](bench/https-probe/README.md) | what the phone's browser can use over plain http and over HTTPS |
| [`src/`](src/) | the trajectory, stepper and bridge-client modules, copied from retraject ([`FROM_RETRAJECT.md`](FROM_RETRAJECT.md)) |
| [`pi/bridge/`](pi/bridge/) | the Pi's real-time part: WebSocket in, pigpio step waves out |
| [`pi/wifi/`](pi/wifi/) | the Pi's WiFi watchdog and network tests |

```sh
npm install
npx playwright install webkit   # once: the browser for the WebKit run
npm test               # every test: Rust, the golden test natively, in V8 and in WebKit, vitest, types, the build, the bridge
npm run golden:pi      # the golden test on arm32v6-01 (cross-compiled, copied to ~/lp there)
npm run golden:webkit  # the golden test and the Chladni smoke test in Playwright's WebKit (also part of npm test)
npm run dev            # the app, with the LAN certificate at https://mac.lp.<domain>/
npm run serve          # the production build, the same way; /#golden runs the engine check, /#chladni draws and times Chladni's defaults
```

Rust lives in `~/.cargo/bin`; the scripts put it on the PATH themselves.
