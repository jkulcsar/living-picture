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
