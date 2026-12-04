# Living Picture

A pen plotter in a picture frame. It hangs on a wall or lies on a desk,
draws a new picture every few hours, keeps every drawing on a paper roll,
and later rolls them back into view one by one. When it isn't drawing, all
you see is the picture.

This repository is its software: the picture engine, the service that runs
the frame on a Raspberry Pi 1, and the app served by the frame. The
hardware build plan lives in retraject's
[`LIVING_PICTURE.md`](https://github.com/jkulcsar/retraject/blob/master/LIVING_PICTURE.md),
where the project grew out of a 1997 robot trajectory planner.

**Status: S0, the foundation, is done; S1, the engine and the studio, is
next.** The plan is [`PLAN.md`](PLAN.md).

| Where | What |
|---|---|
| [`PLAN.md`](PLAN.md) | the software plan: a Rust engine shared by the browser (WebAssembly) and the Pi, the frame service, the app, imports of CAD files and photos, phases S0–S8, risks, open questions |
| [`docs/research/`](docs/research/) | the research behind it: CAD import, photo to plot, raster-to-line algorithms, GPU acceleration, where to host the domain for HTTPS |
| [`bench/runtime/`](bench/runtime/) | TypeScript on Node 22 against Rust on the Pi 1: the benchmark that picked Rust for the frame service |
| [`bench/runtime/results-rate/`](bench/runtime/results-rate/README.md) | the record-rate test: the real bridge feeding two motors while the Pi serves the app |
| [`bench/https-probe/`](bench/https-probe/README.md) | what the phone's browser can use over plain http and over HTTPS |
| [`src/`](src/) | the trajectory, stepper and bridge-client modules, copied from retraject ([`FROM_RETRAJECT.md`](FROM_RETRAJECT.md)) |
| [`pi/bridge/`](pi/bridge/) | the Pi's real-time part: WebSocket in, pigpio step waves out |
| [`pi/wifi/`](pi/wifi/) | the Pi's WiFi watchdog and network tests |

```sh
npm install
npm test               # the copied modules' tests
npm run typecheck
```
