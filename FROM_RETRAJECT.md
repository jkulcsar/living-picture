# What came from retraject

These files were copied from [retraject](https://github.com/jkulcsar/retraject)
at commit `b1ed0bf` (2026-12-03). They are copies, not a dependency:
retraject is finished, and a change made here is not made there. The one
promise between the two is the bridge protocol's version 1, which
retraject owns and this repository's bridge keeps while it grows
version 2 (`PLAN.md` §10, decided 2026-12-12).

| Here | From retraject | Changed since |
|---|---|---|
| `src/trajectory/` | `src/trajectory/` | — |
| `src/stepper/tca.ts`, `tca.test.ts`, `README.md` | `src/stepper/` | — |
| `src/planner/path.ts` | `src/planner/path.ts` | — |
| `src/planner/path.test.ts` | `src/planner/path.test.ts` | the R6 robot-arm pipeline test removed (it needs the arm's kinematics, which a plotter doesn't) |
| `src/hardware/protocol.ts`, `socket.ts`, `encode.ts`, their tests, `bridge.live.test.ts`, `README.md` | `src/hardware/` | `README.md`: its links to `HARDWARE.md` go to retraject's copy on GitHub, and it says the robot page is there (2026-12-11); the links were pinned at `b1ed0bf` until 2026-12-12 and go to retraject's master branch since, as no README carries a commit hash; for the bench Pi's bridge it sends readers to retraject's `pi/bridge/README.md`, and for the pin table to `LIVING_PICTURE.md` §6.1 (2026-12-12) |
| `pi/bridge/` | `pi/bridge/` | `bridge.py` logs how much motion is queued at each wave hand-over (`e9b0cc3`); `README.md` links to retraject's `HARDWARE.md` for the design (2026-12-11), and for the wiring it and `config.example.toml` point to `LIVING_PICTURE.md` §6 (2026-12-12); `README.md` holds the pigpio build steps, copied from retraject's at `f75ea34` and reworded for the frame, and it and `install.sh` say that `install.sh`, which still writes retraject's names, is not for the bench Pi, which runs retraject's own bridge (2026-12-12); `PROTOCOL.md` says that version 1 is frozen and retraject's (2026-12-12) |
| `LIVING_PICTURE.md` §6.2 to §6.4, and the shield's header labels, 3V3 and ground in §6.1 | `HARDWARE.md` §4.1, §8.1 and §8.2 at `f75ea34`, copied on 2026-12-12 | reworded for the frame, where this shield and its drivers go; the three drivers' Vref readings come from the bench log; new here are rule 10, the rule for choosing a motor's current, the TMC2209's values, and the remarks on rule 8 in the finished frame |
| `pi/wifi/` | `pi/wifi/`; retraject removed its own on 2026-12-12, so this is now the only copy | `README.md` no longer names the home network (2026-12-11, in retraject too), and says how to install the files with `deploy.sh` instead of pointing to the owner's private machines repository (2026-12-12) |
| `bench/runtime/protocol.py` | `pi/bridge/protocol.py` | — |
| `app/src/golden/mulberry32.ts` | `rng` in `prototypes/generators/gen.js` (the prototype, which has since moved here, below) | types added; the reference the engine's mulberry32 is tested against |

## Moved, not copied

| Here | From retraject | Changed in the move |
|---|---|---|
| `PLAN.md` | `LIVING_PICTURE_SOFTWARE.md`, the draft of 2026-12-03 at commit `b1ed0bf`, where it stays; retraject kept a pointer file from 2026-12-11 to 2026-12-12, and since then its README's section on the Living Picture links here | rewritten on 2026-12-04 as this repository's founding plan, with the decisions, measurements and research since (its header) |
| `LIVING_PICTURE.md` | `LIVING_PICTURE.md`, moved on 2026-12-10 at commit `bf2ebfd`, where its history stays; retraject kept a pointer file until 2026-12-12, and since then its README links here | the links to `HARDWARE.md`, which stays in retraject, go to its copy on GitHub (those to `MECHANICS.md` did too, until it moved here on 2026-12-12); the software plan's link goes to `PLAN.md`; the kit's arrival on 2026-12-10 recorded. From here on it is changed only here |
| `prototypes/generators/` | `prototypes/generators/`, the picture-generator prototype, moved on 2026-12-12 at commit `915508a`, where its history stays (`gen.js` last changed in `56b210c`, 2026-11-08) | the `.js` and `.mjs` files and `page.html` unchanged, byte for byte: a frozen reference, ported to Rust in S1 (`PLAN.md` §4.1) and never bundled into the app. `README.md` rewritten for its new home; `.gitignore` also keeps PNGs out. `gen.d.ts`, the types the tests use, moved in from `app/src/golden/prototype/`, and the verbatim copy of `gen.js` there (since 2026-12-05) is gone: `app/src/golden/prototype.test.ts` now runs this folder's `gen.js` |
| `docs/research/plotterxy-mechanics.md` | `MECHANICS.md`, the parts list for building the PlotteRXY mechanics, the fallback since the kit was ordered; moved on 2026-12-12 at commit `915508a`, where its history stays (last changed in `f913907`, 2026-12-03) | a note on the move at its head, and its link to `LIVING_PICTURE.md` made relative to its new folder; otherwise unchanged. Kept with the research, as `CLAUDE.md` asks |

## Ported, not copied

| Here | From | What changed |
|---|---|---|
| `crates/engine/src/compose.rs` | the composer in `prototypes/generators/gen.js`: clipping, simplifying, the ink ledger | integer micrometres; Douglas–Peucker with its own stack, in windows of 1,024 points; the cap admits a line piece by piece within each 5 mm cell, and gives back the ink of a run it cut shorter than 2 mm |
| `crates/engine/src/ink.rs` | `prototypes/generators/ink.js` | several pens; a sample's ink spreads across the line's width once a line is wider than 0.75 px (below that, the prototype's bits); a sample at the image's edge keeps the part of it inside |
| `crates/engine/src/plan.rs` | this repository's `bench/runtime/rust/src/plan.rs`, the runtime benchmark's planner | see the module's doc: repeated points skipped, reversals stop, the centripetal limit; without that limit (a switch only the tests reach) it is the benchmark's twin, bit for bit |
| `crates/engine/src/generators/contours.rs` | `contours` in `prototypes/generators/gen.js` | resumable (a row of values, then a row of cells at a level, a unit); each edge's segments in two slots instead of a `Map`; points rounded to the micrometre at the end. The same polylines in the same order, and the same floats where libm's maths gives V8's |
| `crates/engine/src/generators/chladni.rs` | `chladni` and `GENERATORS.chladni` in the same file | the area is a parameter (the prototype's was fixed); parameters outside their ranges, and equal modes, are refused; an ASCII label. At the prototype's area it draws the prototype's lines to the micrometre (the module's doc) |
| `crates/engine/src/caption/futural.jhf` | not from retraject: the Hershey Roman Simplex font from [kamalmostafa/hershey-fonts](https://github.com/kamalmostafa/hershey-fonts) | none; its terms and acknowledgements are in `caption/NOTICE.md` |
