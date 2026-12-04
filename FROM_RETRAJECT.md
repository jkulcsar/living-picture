# What came from retraject

These files were copied from [retraject](https://github.com/jkulcsar/retraject)
at commit `b1ed0bf` (2026-12-03). They are copies, not a dependency:
retraject is finished, and neither project has to stay compatible with the
other. A change made here is not made there.

| Here | From retraject | Changed since |
|---|---|---|
| `src/trajectory/` | `src/trajectory/` | — |
| `src/stepper/tca.ts`, `tca.test.ts`, `README.md` | `src/stepper/` | — |
| `src/planner/path.ts` | `src/planner/path.ts` | — |
| `src/planner/path.test.ts` | `src/planner/path.test.ts` | the R6 robot-arm pipeline test removed (it needs the arm's kinematics, which a plotter doesn't) |
| `src/hardware/protocol.ts`, `socket.ts`, `encode.ts`, their tests, `bridge.live.test.ts`, `README.md` | `src/hardware/` | — |
| `pi/bridge/` | `pi/bridge/` | — |
| `pi/wifi/` | `pi/wifi/` | — |
| `bench/runtime/protocol.py` | `pi/bridge/protocol.py` | — |
| `app/src/golden/mulberry32.ts` | `rng` in `prototypes/generators/gen.js` | types added; the reference the engine's mulberry32 is tested against |

Not copied: the rest of the picture-generator prototype
(`prototypes/generators/` in retraject). It is ported to Rust in S1
rather than copied (see `PLAN.md` §4.1).

## Ported, not copied

| Here | From | What changed |
|---|---|---|
| `crates/engine/src/compose.rs` | the composer in retraject's `prototypes/generators/gen.js`: clipping, simplifying, the ink ledger | integer micrometres; Douglas–Peucker with its own stack, in windows of 1,024 points; the cap admits a line piece by piece within each 5 mm cell, and gives back the ink of a run it cut shorter than 2 mm |
| `crates/engine/src/ink.rs` | retraject's `prototypes/generators/ink.js` | several pens; a sample's ink spreads across the line's width once a line is wider than 0.75 px (below that, the prototype's bits); a sample at the image's edge keeps the part of it inside |
| `crates/engine/src/plan.rs` | this repository's `bench/runtime/rust/src/plan.rs`, the runtime benchmark's planner | see the module's doc: repeated points skipped, reversals stop, the centripetal limit; without that limit (a switch only the tests reach) it is the benchmark's twin, bit for bit |
| `crates/engine/src/caption/futural.jhf` | not from retraject: the Hershey Roman Simplex font from [kamalmostafa/hershey-fonts](https://github.com/kamalmostafa/hershey-fonts) | none; its terms and acknowledgements are in `caption/NOTICE.md` |
