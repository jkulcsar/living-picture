# Living picture — the build plan

*Phase 3 of retraject's
[`HARDWARE.md`](https://github.com/jkulcsar/retraject/blob/master/HARDWARE.md)
("the rig") made concrete. A pen plotter in a box with a glass front.
It hangs on a wall or lies on a desk, draws a new picture every few
hours, keeps every drawing on a paper roll, and later rolls them back
into view one by one. When it isn't drawing, all you see is the picture.
The trajectory mathematics of 1997, leaving a trace on the wall.*

*Moved here from [retraject](https://github.com/jkulcsar/retraject) on
2026-12-10; its history until then is there, up to commit `bf2ebfd`.
`HARDWARE.md` (the electronics bench) stays in retraject, and the links
to it go to its copy on GitHub; what the frame needs from it is in §6
since 2026-12-12. `MECHANICS.md` (the self-built fallback)
followed on 2026-12-12, as
[`docs/research/plotterxy-mechanics.md`](docs/research/plotterxy-mechanics.md).
`pi/bridge/` and `src/hardware/` are this repository's copies
([`FROM_RETRAJECT.md`](FROM_RETRAJECT.md)).*

This is a slow build: many weekends, one phase at a time. Every phase
ends with a **gate**, a test that has to pass before the next phase
starts, and the risky parts are tested on the bench before anything is
built around them.

The software has its own plan, with its own phases alongside these:
[`PLAN.md`](PLAN.md).

**The plotter is bought.** Its mechanics are an LY Drawbot CoreXY A3L
kit, ordered on 2026-11-23 and arrived on 2026-12-10: an A3 pen
plotter of aluminium profile with a servo pen lift. It replaces the
self-built [PlotteRXY](https://github.com/jamescarruthers/PlotteRXY)
first planned; that parts list stays in
[`docs/research/plotterxy-mechanics.md`](docs/research/plotterxy-mechanics.md)
as the fallback. The kit draws a 42 × 29.7 cm picture from the start.
It no longer fits the IKEA BESTÅ box first chosen, so the box is open
again (§9): a bought one, or a frame of its own built on the plotter's
aluminium frame, whose design is kept in Phase 5.

## 1. What we are building

| | |
|---|---|
| Mechanism | LY Drawbot CoreXY "Normal Version A3L": a kit of 2020 aluminium profile with V-wheels, two fixed motors and a servo pen lift. Fallback: build [PlotteRXY](https://github.com/jamescarruthers/PlotteRXY) ([`plotterxy-mechanics.md`](docs/research/plotterxy-mechanics.md)) |
| Picture | up to 42 × 29.7 cm landscape, the kit's drawing area, on a 42 cm paper roll |
| Box | open (§9): a bought box, or a frame of its own built on the plotter's aluminium frame, about 66 × 54 × 15 cm and 7–8 kg (estimates). The plotter alone is 63 × 51 × 12 cm |
| Drive | the bench Pi, arm32v6-01 (§2 of retraject's [`HARDWARE.md`](https://github.com/jkulcsar/retraject/blob/master/HARDWARE.md)), with the bench's CNC shield and its 3 drivers, DRV8825s until TMC2209s replace them (Phase 5); pigpio waveforms. Retraject's bench gets a shield and drivers of its own (§2) |
| Motors | M1, M2: CoreXY, the kit's two steppers. M3: paper take-up. Pen lift: the kit's servo |
| Colours | one pen first, a capped pen rack with 4–6 colours later |
| Operation | schedules stored on the Pi and played on a timer; no cloud, no browser at run time |

Layers, front to back: glazing, mat (passe-partout), the CoreXY
mechanism, paper, backing board. At rest, the gantry, carriage and pen rack park
behind the mat border; the Pi and drivers sit behind the backing board.

## 2. Decisions already made, and why

| Decision | Why |
|---|---|
| CoreXY | Rigid, both motors fixed, so only the light servo cable moves. PlotteRXY was chosen first as the only researched design with a priced parts list and a sizing rule |
| Bought, not built: the LY Drawbot A3L kit (2026-11-23) | Building PlotteRXY from parts (rails cut to length, about 13 h of printing, dozens of small parts from several shops, a pen holder still to design) proved too much. The kit is the same principle with a manual and a pen lift, for EUR 198 against CHF 300–330 in parts. Its lighter 2020 frame is the price; the Phase 2 gate shows whether it matters |
| The A3 size from the start | A 42 × 29.7 cm picture now, rather than a smaller one in the IKEA box first. The cost: the BESTÅ no longer fits, so the box is open again |
| The kit's controller kept, but not used | Its GRBL firmware plans the motion itself; here the engine plans it, in the browser for the preview and on the Pi for the drawing, and the Pi plays the steps. Left intact, it draws a reference before the conversion and returns the machine to stock in minutes |
| Gantry beam vertical when hanging, if the kit allows | The beam's weight rests on the bottom rail's wheels; the belts only hold the light pen carriage. Whether the kit hung landscape does this depends on which way its beam runs (§9) |
| The kit's servo pen lift, with a spring if needed | Keeps the carriage light and frees M3 for the paper; a spring sets pen pressure in any orientation, while a pen pressed by its own weight only works flat |
| Paper: catch-free spring supply roll, worm-geared take-up | The spring keeps tension and rewinds; the worm gear holds when unpowered, because a plain NEMA17 is back-driven by the spring |
| Replay found by margin marks | Step counts alone drift (slip, humidity, a changing roll diameter); a pigment bar read by a TCRT5000 sensor gives a fixed reference |
| One CNC shield carries all the drivers | It has four sockets (three used, one spare), one screw terminal for the motor supply and one shared enable line, which is what the GPIO plan uses (§6). The single-driver carrier boards first planned had sold out when the bench kit was ordered. The price: the drivers cannot be switched off one by one |
| Each project its own electronics (2026-12-12) | The frame takes arm32v6-01 with the bench's CNC shield and drivers. Retraject's bench moves to arm32v6-02 with a shield and drivers of its own, to be bought, and keeps the three 17HS4401 motors and the 12 V / 1.5 A supply with its jack adapter; the frame runs on the kit's 12 V / 2 A supply until Phase 5. So retraject's robot page keeps working on retraject's version-1 bridge while the frame is built ([`PLAN.md`](PLAN.md) §10, §14 question 22) |
| TMC2209 drivers in the frame | Every quiet build in the research uses Trinamic drivers; they plug into the same sockets on the shield in step/dir mode |
| One engine, in Rust, in the browser and on the Pi (2026-12-03) | The generators, the composer and the motion planner are one Rust crate, compiled to WebAssembly for the browser's preview and natively for the Pi 1, so the preview is what the frame draws. On the Pi 1 the runtime benchmark measured Rust against TypeScript on Node 22 (a service answering 0.05 s after launch against 8.9 s, in 2.6 MB against 56 MB) and ran one crate both ways, so neither a Python port nor Node is needed; Node was removed from the Pi ([`PLAN.md`](PLAN.md) §2 and §13). A newer Pi inside the frame stays a fallback only |
| Schedules stored on the Pi | Two commercial wall robots (Scribit, iBoardbot) stopped working when their makers' servers went down |
| Pen rack that caps the pens | Pens dry out between drawings; HP's 1979 pen changer (US 4,135,245) both swapped and capped pens |
| Own frame: box built on the plotter's aluminium frame, thin panels | The extrusion ring is already a frame of the right size; panels screw into its slots, saving a separate box and 2–3 kg |
| Own frame: acrylic only for the glazing | It is denser than plywood, so it saves nothing as panels; as glazing it saves about 1 kg over glass and cannot shatter |

### The motors question

No different motors are needed for the CoreXY axes: the kit's two
steppers drive them, and the bench kit's three 17HS4401s stay on the
bench and as spares. Stepper noise comes mostly from the driver's
current control, from speed, and from the frame's resonance, not from
the motor itself. The plan for quiet is TMC2209 drivers in their quiet
StealthChop mode, slow drawing speeds, moderate belt tension, and a
damped box. The exception is the paper take-up: its final motor is a
NEMA17 with a worm gearbox (around 1:20–1:50), bought in Phase 1.

## 3. How we work

- **You** order, wire, assemble, test, and send photos and measurements.
- **Claude** writes the software (the Pi bridge and player, the browser
  side), the OpenSCAD models for custom printed parts, the calculations
  and the documentation, and reviews photos.
- One change at a time, verified before the next. Results go into this
  file's phase sections as they happen.
- Printed parts are batched per phase, since the printer is borrowed.
- The power-up rules of §6.4 apply throughout.

## 4. Phases

Weekend counts are rough; nothing here is on a clock.

### Phase 0: the bench works (2–3 weekends)

Phases 1 and 2 of retraject's
[`HARDWARE.md`](https://github.com/jkulcsar/retraject/blob/master/HARDWARE.md).
This is the software foundation everything else stands on.

1. **Done 2026-11-30 to 12-03:** the kit (`HARDWARE.md` §8.1) arrived;
   the shield checks passed, Vref is set on all three drivers, and all
   three axes are wired. The bench log is the "Retraject Bench Log"
   artifact; its findings are in §6.2 and §6.3.
2. **Done:** pigpio's daemon is a system service on the Pi that starts at
   boot (installed by the bridge's `install.sh`).
3. **Done:** Claude wrote the bridge, [`pi/bridge/`](pi/bridge/): a
   Python service on the system Python (plus apt's `python3-websockets`),
   WebSocket in, padded pigpio waves out, with `ACK`, `ESTOP`, a
   stop-on-disconnect, and a `DONE` report that carries per-axis step
   counts. On the Pi: `sh install.sh`, then `bench_waves.py --pigpio`
   (can a Pi 1 build waves fast enough?) and `send_move.py`.
4. **Done 2026-12-03:** Claude wrote the browser side,
   [`src/hardware/`](src/hardware/): `protocol.ts` (the frames, checked
   byte for byte against `protocol.py`), `encode.ts` (a plan to the
   record stream, rest-to-rest paths through the 1997 quantizer),
   `socket.ts` (the credit loop, e-stop) and
   [`panel.ts`](https://github.com/jkulcsar/retraject/blob/master/src/hardware/panel.ts),
   the robot page's "4 · Bench — real motors" folder, which stays in
   retraject with the page. A live test drove the real Pi from Node: a
   taught three-joint path, every step count matching.
5. **Done 2026-12-03:** first move on one axis, `send_move.py`'s quintic
   profile; smooth at 1/16 microsteps, back on its mark.
6. **Done:** the second and third axes are wired, and the robot page
   has run taught paths on all three motors with the 12 V in, several
   times, by 2026-12-12 (reported by the owner).

**Gate, passed 2026-12-03:** ten runs on all three axes, every per-axis
step count matching the plan, and every shaft back at its paper
pointer.

### Phase 1: retire the big risks (2–3 weekends, partly in parallel)

The concept's riskiest parts, tested before anything is built around
them.

**1A, pen test** (start first; the cap part runs by itself for three days):
1. Buy 2–3 candidate fineliners (Staedtler pigment liner 308, Staedtler
   triplus 334, a Sakura Micron) and a pressurised ballpoint, the Uni
   PowerTank that Stoli draws with. A pressurised ballpoint writes on a
   vertical sheet and does not dry out uncapped, so it may need no cap.
2. Print simple caps with a silicone or closed-cell foam insert
   (Claude provides the OpenSCAD model).
3. Cap the fineliners pointing sideways, as on the wall, for 72 hours;
   leave the ballpoint uncapped; then draw.
4. Stack test on the candidate paper, drawn by the kit as delivered
   (Phase 2, step 4), or by hand with a ruler if it hasn't arrived yet:
   patches of 1, 2, 4, 8 and 16 coverings of parallel lines about 1 mm
   apart. Note
   where each pen soaks, pills or tears the paper. This sets the ink cap
   per pen and paper, which decides how dark the sweeps (§5) may get.

**Gate:** at least one pen starts a clean line on the first stroke after
72 hours, and the stack test gives an ink cap for that pen.

**1B, paper rig** (on the bench, no plotter needed):
1. Buy a catch-free spring roller (an insect-screen spring roller, or a
   roller blind with its catch removed), a 42 cm paper roll, a TCRT5000
   sensor module, and a NEMA17 worm-gear motor.
2. Build a simple board: supply roll at the top, a rounded-edge backing
   board, take-up spool at the bottom driven by the worm-gear motor.
3. Claude adds paper commands to the bridge: advance by steps, read the
   sensor, and creep onto a mark's edge, always from the same direction.
4. Draw marks by hand with a pigment pen, run 20 advance-and-rewind
   cycles, and measure where each mark stops.

**Gate:** every mark stops within 1 mm of its first position over 20
cycles; the paper lies flat on the board with no curl lifting it.

**1C, noise baseline:**
1. Buy two TMC2209 SilentStepSticks (about CHF 14 each at DigiKey).
2. Fit one to a socket on the shield: logic at 3.3 V, Vref about
   1.1 V for 0.8 A, and nothing bridged on the third microstep position.
   On the TMC2209 that pin picks the chopper mode, and low is the quiet
   one. The first two positions set the step size from the TMC2209's
   own table: both bridged gives 1/16 steps.
3. Measure one motor at 1 m with a phone sound meter, DRV8825 versus
   TMC2209, at several speeds.

**Gate:** the TMC2209 is clearly quieter; we have numbers to compare the
finished frame against.

### Phase 2: the flat plotter, the LY Drawbot A3L (3–4 weekends)

Assemble the kit, draw with it as delivered, then move its motors and
servo over to the Pi. All of it on a desk first, where gravity still
helps the pen. Drawing as delivered needs neither the Pi nor Phase 0, so
it can start as soon as the parcel is collected.

1. **Ordered 2026-11-23, arrived 2026-12-10:** the LY Drawbot CoreXY
   "Normal Version A3L" (AliExpress, article L10065), EUR 198 shipped
   free to a German address. From the listing:
   - frame 630 × 510 × 120 mm of 2020 aluminium profile, drawing area
     420 × 297 mm;
   - CoreXY with both motors fixed, two steppers, a 9 g servo lifting
     the pen holder on a small linear guide;
   - a GRBL controller that can also drive a laser, and a 12 V / 2 A
     adapter;
   - shipped disassembled, with a manual.

   It is worth more than the CHF 150 a person may bring into
   Switzerland free of VAT per day, so declare it when bringing it in
   (the QuickZoll app, or at the border) and pay 8.1% VAT on the full
   value.
2. Have a base board cut at a DIY store: MDF or plywood, at least the
   frame's 63 × 51 cm, 10–12 mm thick and flat. The frame stands on it
   and the paper is taped to it; later it carries the paper rolls
   (Phase 4).
3. Assemble the kit by its manual: square the frame, tension the belts
   moderately. Send photos of:
   - the pen slide: whether a spring presses the pen down, or only its
     own weight;
   - which way the gantry beam runs, along the long side or across it;
   - the motors' labels (model, rated current) and their connectors;
   - limit switches, if the kit has any.
4. **Draw as delivered**, with the kit's controller and adapter, from
   Inkscape and UGS on the Mac (the Mac mini needs a USB-C cable or
   adapter for the controller's port). Use sheets of about 42 × 32 cm cut
   from the paper roll. Draw:
   - the 1A stack test, now by machine;
   - a reference square, ten times on top of itself, kept as the
     baseline for the converted machine. If the converted machine draws
     worse, the cause is the new drive, not the mechanics.
5. **Convert**, leaving the kit's controller as it is:
   - the two motors to the X and Y sockets of the bench's shield, which
     moves into the frame with arm32v6-01 (§2), after the steps in
     [`PLAN.md`](PLAN.md#when-the-pis-swap-roles) §11, "When the Pis swap
     roles". First measure the coil pairs (§6.4, rule 5), set the
     drivers' current for these motors (it is still set for the bench's),
     and change the caps under both drivers from 1/16 to 1/8 steps
     (§6.3);
   - the servo's signal to GPIO 12, its 5 V from a 12 → 5 V buck module,
     its ground tied to the Pi's;
   - the 12 V from the kit's 2 A supply, through a jack adapter that fits
     its plug (the bench's supply and jack adapter stay with retraject,
     §2); measure its polarity first.
6. Homing with hall sensors and magnets (silent, no clicking switches).
   Claude designs small clips that hold them on the 2020 profile.
7. Claude adds the plotter software:
   - the CoreXY mapping (`A = k·(x + y)`, `B = k·(x − y)`);
   - SVG import flattened to about 0.1 mm;
   - path ordering with reversal and joining (0.15–0.5 mm);
   - timed pen up and down, with the servo pulse switched off after each
     move;
   - starting speeds from saxi's defaults (pen down 50 mm/s at 200
     mm/s², pen up 200 mm/s at 400 mm/s²).
8. Calibrate steps per mm and check squareness with a drawn test square.

**Gate:** a full-size drawing driven from the Pi; a square drawn ten
times on top of itself shows one line, under 0.3 mm spread. If the
reference square from step 4 already misses that, the kit's frame is the
limit, not the drive.

### Phase 3: upright (1–2 weekends)

1. Fix the frame's legs to the base board and hang the board on a wall,
   landscape; two screws in wall plugs will do until the box comes in
   Phase 5. If the legs have no screw holes, Claude designs printed
   clamps. Hung landscape, the gantry beam runs vertical or horizontal,
   depending on the kit (§9).
2. Add the ADXL345 tilt sensor; the software picks the park border and
   the pen preload from gravity's direction.
3. Test parking: drive to the padded stop at the bottom, switch the
   drivers off, and check that nothing moves.
4. Pen pressure: a pen slide pressed down only by its own weight lifts
   off the paper upright. If the kit's slide is like that, add a light
   spring (a rubber band for the first test, then a small bolt-on
   Claude designs), and tune it until upright drawings match the desk
   drawings.

**Gate:** the Phase 2 test drawing comes out the same upright as flat;
the carriage stays parked with the drivers off.

### Phase 4: paper and the living cycle (3–4 weekends)

1. Move the Phase 1B rig onto the plotter's base board: supply roll
   above the frame, take-up below, the paper running under the frame
   across the drawing area, the base board as the backing board. Note
   whether the rolls fit inside the frame's outline or sit outside it:
   that sets the box's height (Phase 5).
2. The plotter draws its own registration mark in the hidden margin
   after each picture.
3. Claude writes the player on the Pi:
   - schedules uploaded once from the browser and stored on the SD card;
   - a systemd timer for live mode (draw, cap, park, advance) and
     gallery mode (rewind to the previous mark, show);
   - quiet hours;
   - resuming correctly after a power cut (first the cold-start test in
     §9, "The 12 V in the finished frame");
   - a log you can read from the browser.

**Gate:** ten pictures drawn on the schedule, then replayed in order,
each landing within 1 mm of where it was drawn, with a power cut in the
middle.

### Phase 5: the enclosure (about 2 weekends for a bought box, 4–6 for the own frame)

The plotter has hung on its base board since Phase 3. This phase turns
it into a picture. The IKEA BESTÅ box first chosen is too small for the
kit (63 × 51 cm against about 56 × 60 cm inside), so which box replaces
it is open (§9). Two routes:
- **Route A, a bought box**, if one turns up with a glass door over the
  whole front. Inside it needs the frame plus clearance, about
  66 × 54 cm, more in height if the paper rolls sit outside the frame
  (Phase 4 shows), and about 15 cm of depth.
- **Route B, the own frame** (below): panels screwed to the plotter's
  aluminium frame. Designed and ready.

Either way:
1. **Mat:** have a framer cut a mat with a window of about 40 × 28 cm.
   Its borders cover the motors, the parked gantry and later the pen
   rack.
2. Hold the mat behind the glass on magnets, so it lifts off when the
   door opens for pens and paper.
3. **Power:** one 12 V supply of at least 3 A for everything; the
   12 → 5 V buck module from Phase 2 now feeds the Pi as well as the
   servo. The bench supply's 1.5 A is too tight for motors, Pi and servo
   together, and the kit's 2 A adapter has little to spare. One cable
   leaves through a hole in the back. With one supply, the 12 V can no
   longer wait for the Pi (§6.4, rule 8): settle that first (§9).
4. Mount the Pi and the shield behind the backing board, with one
   connector per motor and sensor. The shield has pins underneath: put
   it on standoffs or a printed tray.
5. Fit the TMC2209s in place of the DRV8825s.
6. Hide everything:
   - only a flat three-wire ribbon moves, to the servo;
   - light, if any, comes from the top and bottom edges only, so the
     gantry casts no shadow.
7. Wall: into studs or proper wall plugs. Desk: lay it on its back on
   felt pads or rubber feet.

**Gate:**
- At rest, nothing technical is visible from the front.
- A full live cycle runs on the wall.
- Noise at 1 m is at or below the Phase 1C TMC2209 baseline.
- Pens and a paper roll can be changed through the door in under five
  minutes.

#### Route B: the own frame

The box is built **on** the plotter's aluminium frame rather than around
it. The kit's 2020 rectangle is already a ring the size of the picture
frame (63 × 51 cm), so thin panels screw straight into its slots with
T-nuts. No separate box, no joinery, no glue, and 2–3 kg lighter than a
classic box. The numbers below are estimates until the kit is
assembled.

**Structure, front to back:**

| Part | Material | Fixed to |
|---|---|---|
| Front door: bezel, glazing, mat | slim wood or aluminium moulding; 3 mm anti-reflective acrylic; mat board | hinges on the left, magnets on the right |
| Side panels (4), about 140 mm deep (set from the assembled plotter) | 4 mm poplar plywood, or 3 mm aluminium composite | the extrusion's outer slots at the front; printed corner brackets at the back |
| Backing board | the base board from Phase 2, or 5 mm aluminium composite or plywood, rounded top and bottom edges | the frame's legs, which set the pen's reach |
| Paper rolls | supply above, take-up below the backing board | drop-in brackets on the side extrusions, reachable through the front door; outside the ring if they don't fit inside it (Phase 4) |
| Electronics plate | 4 mm plywood | standoffs behind the backing board |
| Back panel | 4 mm poplar plywood with ventilation slots and one cable exit | the corner brackets; removable with 8 screws |
| French cleat | 18 mm hardwood batten cut at 45° | bolted through the back panel to the top extrusion, never to the plywood alone |

**Weight budget (estimates from material densities):**

| Part | kg |
|---|---|
| The kit's aluminium frame (about 3 m of 2020) | 1.5 |
| Motors: the kit's two steppers and the worm-geared take-up | 1.0 |
| Carriage, wheels, belts, printed parts | 0.5 |
| Paper rolls and spring roller | 0.6 |
| Backing board | 0.3–0.8 |
| Pi, drivers, wiring | 0.3 |
| Panels and bezel | 1.0–1.5 |
| Glazing: 3 mm acrylic (or 2.5 mm glass) | 1.3 (2.3) |
| **Total** | **≈ 6.5–7.5 (7.5–8.5 with glass)** |

A classic box of 12 mm solid wood would add 2–3 kg. Acrylic panels
would not save weight either: acrylic is denser than plywood (3 mm
acrylic ≈ 3.6 kg/m², 4 mm poplar plywood ≈ 1.8 kg/m²), bendier at the
same thickness, cracks at screws, attracts dust, and clear sides would
show the mechanism. Acrylic belongs only in the glazing, where it saves
about 1 kg over glass and cannot shatter.

**Requirements the design must meet:**
- Pens and paper are reached through the front door, without tools and
  without taking the frame off the wall.
- The cleat hangs from the aluminium frame, so the plywood never carries
  the weight.
- The mat clears the parked gantry by a few millimetres; nothing touches
  the drawn side of the paper.
- One power cord leaves the box; ventilation slots at the top and bottom
  of the back.
- The same box works lying on its back on a desk.

**Steps:**
1. Freeze the dimensions from the finished plotter: the extrusion ring,
   the gantry's front clearance, the pen's reach to the paper, and the
   space the rolls and electronics need behind the backing board.
2. Claude draws the enclosure:
   - panel outlines with every hole, as DXF files for laser cutting;
   - the mat window, about 40 × 28 cm;
   - standoff positions;
   - the printed parts: back corner brackets, roll brackets, hinge
     blocks, cable guides.
3. Order:
   - laser-cut panels (poplar plywood, or aluminium composite from a sign
     maker);
   - the mat, cut by a framer;
   - anti-reflective acrylic cut to size;
   - the bezel moulding, or have the framer build the door frame;
   - hinges, neodymium magnets, felt tape;
   - standoffs, T-nuts for the kit's profile, and screws;
   - the cleat batten.
4. Move the electronics onto their plate behind the backing board, with
   one connector per motor and sensor, so the back panel and the door
   come off without rewiring.
5. Fit the side panels to the extrusion ring, then the printed back
   corner brackets.
6. Fit the back panel. Run the single power cord out through a strain
   relief, and line the inside of the panels with thin felt to damp
   resonance.
7. Assemble the door: acrylic and mat in the bezel, a felt gasket at the
   back. Hang it on the left, add magnets on the right, and check the
   clearance to the parked gantry.
8. Wall: a matching cleat into studs or proper wall plugs, and a felt
   spacer at the bottom. Desk: four rubber feet on the back panel, at
   the standoff points.

### Phase 6: colours (3–5 weekends)

1. Claude designs the pen holders and rack: each pen permanently in its
   own holder with a magnet face and a three-point seat; a rack along the
   bottom border with forks, detent magnets, a silicone cap and a sensor
   in every slot.
2. Print, fit four holders, calibrate each pen's offset.
3. Claude extends the player: one layer per stroke colour, a pick, verify,
   draw, return sequence, light colours first.

**Gate:** a four-colour drawing registers within 0.2 mm between colours;
50 pick-and-park cycles each upright and flat with no miss.

### Phase 7: living with it (ongoing)

- Content: the generator engine (§5) grows new families. It is pure
  software, so it can grow at any time, independently of the hardware
  phases.
- A playlist page in the browser.
- Watching pens wear out, paper choices, seasonal humidity.

## 5. The content engine

Without uploads, the frame still has something to draw: an engine that
generates pictures from mathematics and physics, sized to the frame.
Uploaded SVG or DXF drawings join the same queue and pass through the
same steps.

**Pipeline:** generator → composer → path order → budget check →
planner → player.
- **Generators** draw *for* the frame. They receive the drawing area
  (42 × 29.7 cm) and its margins, and return polylines in millimetres.
  Each is a pure function of its parameters and a seed, so every picture
  can be reproduced, and each is logged.
- **The composer** clips to the drawing area and simplifies lines (about
  0.1 mm). It joins ends that nearly touch (0.15–0.5 mm), and controls
  density through each generator's spacing parameter: a line spacing of
  roughly 1.5–4 mm for a 0.3 mm pen.
- **Path order:** nearest-neighbour ordering with reversal, to cut
  pen-up travel.
- **Budget check:** pen-down length, pen-up travel and the number of pen
  lifts give an estimated drawing time (pen down 50 mm/s, pen up
  200 mm/s, 0.24 s per lift). A picture is thinned or regenerated if:
  - its drawing time exceeds its family's budget (about 40 minutes for
    the fineliner families; sweeps are planned as drawings of an hour or
    more);
  - it leaves large areas empty;
  - it piles up ink in one spot.

  An ink limiter keeps every 5 mm square under a cap, breaking a line
  where it would overfill a square: about 45 mm of line for a fineliner,
  and for the ballpoint whatever the 1A stack test allows (the sweeps
  prototype uses 300 mm as a placeholder). The prototype
  ([`prototypes/generators/`](prototypes/generators/README.md)) showed it
  is needed: Bohmian trajectories crowd at the slits, and a harmonograph's
  fading centre gets heavy. Good fineliner pictures took 5–25 minutes.
- **Planner and player** take these paths as they take any others.

**Families**, all drawn as lines: streamlines, contour lines, nodal lines
and trajectories, which is what a pen draws best.

| Family | Mathematics | A natural series for one roll |
|---|---|---|
| Chladni figures | nodal and contour lines of cos(nπx)·cos(mπy) − cos(mπx)·cos(nπy) | the mode pairs (n, m), climbing |
| Flow past a spinning cylinder | streamlines ψ = U·y·(1 − a²/r²) + (Γ/2π)·ln(r/a) | circulation Γ from 0 to 4πUa: symmetric flow becomes lift |
| Kármán vortex street | streamlines of two staggered vortex rows, h/l ≈ 0.281 | background flow, or time steps |
| Bohmian double slit | trajectories dq/dt = Im(∂ψ/∂q ÷ ψ) of two free Gaussian packets (exact solution) | slit separation, or packet width |
| Harmonograph | damped sums of sines: one continuous line | frequency ratio and detuning |
| Curl-noise flow | evenly spaced streamlines (Jobard–Lefer) of a divergence-free noise field | noise seed or scale |
| Sweeps | arcs of fluid carried by RK4 through a vortex with kinematic-simulation turbulence (Kolmogorov spectrum), optionally a breathing ring of satellite vortices; each arc drawn every few steps | the seed, or the turbulence strength |
| Retraject's own | taught tool paths, fields of manipulability ellipses | one taught program, step by step |

**Sweeps, after Stoli.** Stoli's drawings get their depth from stacking,
not from a richer formula: one line drawn hundreds of times, each copy
moved a little by a slowly changing flow. The stack reads as a
translucent veil, darker where copies bunch up, with a dark crease and a
crosshatch where the veil folds. Three things follow for the build:
- **The pen.** It takes a pressurised ballpoint, as Stoli uses; a
  fineliner would soak the paper. The 1A pen test now covers it.
- **The budget.** A sweep draws 80–210 m of line, about 30–80 minutes;
  richer ones run for hours. The frame computes the next picture while
  the current one hangs.
- **Compute.** The prototype computes a sweep in 1–11 s on a Mac, so
  minutes on a Pi 1. Computing longer buys more sheets and finer flow.

**Series and the roll.**
- A curator picks a family and a parameter sweep for each roll, so the
  10–20 pictures on it form a series, not a random sequence.
- Gallery mode then plays the roll back like a slow flip-book, one frame
  every few hours.
- It avoids repeating a family on consecutive rolls.

**Signature.** Each picture can carry a small caption in the margin,
drawn with a single-stroke Hershey font (fonts made for plotters):
family, parameters, seed and date.

**Code, and where it runs.** The generators are part of the software's
engine ([`PLAN.md`](PLAN.md) §3), one Rust crate that also holds the
composer and the motion planner, compiled to WebAssembly for the browser
and natively for the Pi 1 (§2). The browser previews exactly what the
frame will draw, and the Pi runs the same code, so it can later generate
a roll's series without a browser ([`PLAN.md`](PLAN.md) §4.1).

## 6. GPIO and power plan (draft)

What a builder needs for the frame's electronics is in this section. The
shield's facts, the driver settings and the power-up rules were copied on
2026-12-12 from retraject's [`HARDWARE.md`](https://github.com/jkulcsar/retraject/blob/master/HARDWARE.md)
(§4.1, §8.1 and §8.2), because the shield and drivers they describe go
into the frame (§2). This copy is the frame's, and is kept up here.

### 6.1 Pins

| Function | BCM GPIO | Pi header pin | Shield header |
|---|---|---|---|
| M1 STEP / DIR (socket X) | 17 / 27 | 11 / 13 | X.STEP/DIR |
| M2 STEP / DIR (socket Y) | 22 / 23 | 15 / 16 | Y.STEP/DIR |
| M3 STEP / DIR (socket Z) | 24 / 25 | 18 / 22 | Z.STEP/DIR |
| Driver enable, shared, active low | 5 (pulled up at boot, plus the shield's 10 kΩ) | 29 | EN |
| Driver logic supply | 3V3 | 1 (or 17) | 5V, in the top-right block; not 3V3 (§6.2) |
| Ground | GND | 6 (or 9, 14, 20, 25) | GND, in the top-right block |
| Pen servo | 12 | 32 | — |
| Home sensors X / Y (hall) | 6 / 16 | 31 / 36 | — |
| Paper mark sensor (TCRT5000) | 20 | 38 | — |
| Tilt sensor ADXL345 (I2C) | 2 / 3 | 3 / 5 | — |
| Pen rack slot sensors (Phase 6) | 19, 26, 21, 13 | 35, 37, 40, 33 | — |

Power every sensor module (hall sensors, TCRT5000, ADXL345) from the Pi's
3.3 V, never 5 V. A module fed 5 V drives 5 V into the Pi's pins, which
are not 5 V tolerant. The sensors and the servo wire to the Pi, not to
the shield: its end-stop pins lead only to the Arduino header. The Pi has
two 3V3 pins, so the breadboard from the bench kit shares 3V3 and GND
among the shield and the sensors.

The enable line sits on a GPIO that is pulled up while the Pi boots, so
the drivers stay disabled until the bridge takes over. All drivers switch
on and off together, the paper motor included. Step and direction
pins are on GPIOs that are pulled down at boot. The servo uses pigpio's
`gpioServo`, never hardware PWM, which would cancel the running step
waves.

The kit's two motors plug into sockets X and Y, and its servo's signal
into GPIO 12. The servo takes its 5 V from the 12 → 5 V buck module, its
ground tied to the Pi's. The buck module's 12 V input comes from the
jack adapter's terminals, next to the shield's, never through the
breadboard (§6.4, rule 3).

### 6.2 The shield and its drivers

A CNC Shield V3.00 and three DRV8825 modules, ordered on 2026-11-14 and
checked on 2026-11-30:

- **Where it stands.** The shield has bare pins underneath. Stand it on
  something that does not conduct, never on the plotter's aluminium
  frame.
- **Which way round a driver goes.** Counted from the corner marked EN,
  a socket's positions are EN, M0, M1, M2, RST, SLP, STEP, DIR (M0 to M2
  set the microsteps, §6.3; they aren't the motors M1 to M3). This
  shield hardly prints that mark. To find it with a continuity test: the
  end hole that beeps to the screw terminal's plus is VMOT, and EN is the
  hole directly across from it, which also beeps to the header's EN pin.
  Mark the corner. Counted from the wrong end, holes 5 and 6 are M2 and
  M1, which read open and look like a missing RST–SLP link.
- **The logic supply** goes to the pin clearly labelled 5V in the
  top-right block (RX, TX, 5V, 3V3 beside SCL, SDA, GND, RST), and it
  gets the Pi's 3.3 V. The 3V3 pin beside it is a trap: it only passes an
  Arduino's own 3.3 V through and does not reach the drivers, which then
  stay asleep. The left header's bottom pair, printed "SV/GND", is not
  used.
- **EN** reads about 10 kΩ to the 5V pin: the shield pulls enable up
  itself, so no extra resistor is needed.
- **RST and SLP** are linked in every socket, by the shield. These
  DRV8825 modules leave them separate, and a driver on a board without
  the link stays in reset.
- **Why a driver sleeps:** the shield feeds the socket position where the
  DRV8825 has FAULT from its 5V pin, and a 10 kΩ resistor on the module
  takes that on to SLEEP. So until the 5V pin has the Pi's 3.3 V, a
  driver sleeps and its potentiometer reads 0 V.
- **The capacitor** beside each socket is 100 µF, 50 V. The driver needs
  at least 47 µF, rated above the supply voltage.
- **The drivers' sense resistors** are R100 (0.1 Ω), which sets the
  formula in §6.3.
- **The fourth socket (A)** can copy another axis or run from its own step
  and direction pins.
- **Each motor's 4-pin plug** goes on the motor header beside its socket.

### 6.3 Motor current and microsteps

**Current, DRV8825.** With R100 sense resistors the limit is
I = 2 × Vref, so Vref is half the current wanted. Aim for the motor's
rated current or 1.2 A, whichever is lower: the driver carries about
1.5 A per phase without a fan, and the bench's 17HS4401s, rated 1.7 A,
run at 1.0–1.2 A (Vref 0.50–0.60 V).

- Set it by §6.4, rule 2. With the Pi off it reads 0 V whatever the
  potentiometer's position, so don't turn it up then.
- The three drivers are still set for the bench's motors: 0.578 V on X,
  0.568 V on Y and 0.580 V on Z (2026-12-03), about 1.15 A. Set X and Y
  again for the kit's motors, and Z for the paper motor, before
  connecting them.
- Measure every new driver before its first motor. The one now in X came
  set to 1.66 V, which is 3.3 A.
- The TMC2209 has its own values: about 1.1 V for 0.8 A (Phase 1C).
- The 12 V supply sees less than the coil current: about 0.3–0.4 A per
  motor at 1.0–1.2 A, by estimate. When the loaded plotter runs fast,
  watch for the kit's 2 A supply cutting out.

**Microsteps.** Each socket has three jumper positions under the driver,
M0 to M2 (not the motors M1 to M3). Fit the caps before seating the
driver; to change them later, lift the driver out by §6.4, rule 6.

| Step size | Caps for the DRV8825 | Caps for the TMC2209 |
|---|---|---|
| 1/8, the plan's ([`PLAN.md`](PLAN.md) §9) | M0 and M1 | none |
| 1/16, the bench's, still fitted | M2 | M0 and M1 |

So the same caps mean another step size once the drivers change. On the
TMC2209 the M2 position stays open (Phase 1C). Never run on full steps
(no caps on a DRV8825): an unloaded 17HS4401 lost steps to resonance on
the way to 375 steps/s, and ran the same move smoothly at 1/16
(2026-12-03).

### 6.4 Power-up rules

They apply in every phase, on the bench and in the frame.

1. Never connect or disconnect a motor while its driver is powered: it
   can destroy the driver.
2. Set Vref with no motor connected, the Pi on (its 3.3 V wakes the
   driver) and the 12 V on. Then 12 V off, connect the motor, 12 V on.
3. Keep 12 V off the breadboard and away from the Pi: 12 V on a header
   pin destroys it. From the jack adapter it goes to the
   shield's screw terminal and the buck module's input, nothing else.
   Jumper wires are thin: use two side by side for each pole. The
   supply must be DC. Before the first connection, measure the jack
   adapter's terminals: +12 V must be on the + terminal. Assume the
   shield has no reverse-polarity protection.
4. Feed the shield's 5V pin from the Pi's 3V3 (header pin 1 or 17), never
   5 V, and tie the Pi's GND to the shield's.
5. Before a new shield's or motor's first power-up, check with the
   multimeter: in each socket RST and SLP are connected; each motor coil
   reads a low resistance (about 1–2 Ω on the 17HS4401; the kit's motors
   may differ) and the cross pairs are open. At the cable's 4-pin plug,
   each coil sits on two neighbouring pins (1–2 and 3–4).
6. Before lifting a driver out or plugging one in, switch the 12 V off
   and unplug its motor. Plug the driver in with its EN pin at the socket
   corner marked EN (§6.2): fitted the wrong way round, it can be
   destroyed when 12 V comes on.
7. Fit the stick-on heatsink so that it bridges no pins.
8. Switch the 12 V on only after the Pi has booted and the bridge is
   running, and off before the Pi shuts down or reboots. While the Pi
   boots (about a minute), nothing drives its pins. A frame that runs
   unattended (Phase 4) can't follow this rule after a power cut, nor can
   Phase 5's single supply at any time; §9 has the question.
9. Shut the Pi down (`sudo shutdown -h now`) before pulling its power, to
   protect the SD card.
10. If the buck module is adjustable, set its output to 5 V with the
    multimeter before connecting anything to it.

## 7. Shopping by phase

| Phase | Item | Approx. |
|---|---|---|
| 0 | bench kit for three axes (retraject's [`HARDWARE.md`](https://github.com/jkulcsar/retraject/blob/master/HARDWARE.md) §8.1), ordered 2026-11-14 | CHF 103.70 |
| 1A | 2–3 candidate fineliners, a Uni PowerTank pressurised ballpoint, silicone or foam for caps | CHF 25 |
| 1B | catch-free spring roller (or a blind to strip) | CHF 30–40 |
| 1B | 42 cm paper roll (e.g. HP Q1446A, 90 g, 45.7 m); the first drawings use sheets cut from it | to price |
| 1B | TCRT5000 module, NEMA17 worm-gear motor | to price |
| 1C | 2 × TMC2209 SilentStepStick (DigiKey) | CHF 28 |
| 2 | LY Drawbot CoreXY A3L kit (AliExpress), shipped free to a German address, ordered 2026-11-23, arrived 2026-12-10; plus 8.1% Swiss VAT when declared at the border | EUR 198 + about CHF 15–20 |
| 2 | base board, MDF or plywood, about 63 × 51 cm or larger, 10–12 mm, cut at a DIY store | to price |
| 2 | jack adapter with screw terminals that fits the plug of the kit's 12 V / 2 A supply; 3 more microstep caps for the shield (§6.3) | to price |
| 2 | 12 → 5 V buck module rated for at least 2 A (the servo now, the Pi later) | to price |
| 2 | USB-C cable or adapter for the kit's controller on the Mac mini | to price |
| 2 | hall sensors and magnets (the servo comes with the kit) | CHF 10 |
| 3 | ADXL345 module | to price |
| 5 | a bought box, or the own frame's parts: laser-cut panels, AR acrylic, bezel moulding, hinges, magnets, standoffs and T-nuts, cleat batten | to price |
| 5 | mat cut by a framer, magnets, felt pads | to price |
| 5 | 12 V / 3 A supply, LED strip | to price |
| 5 | 1 more TMC2209 | CHF 14 |
| 6 | magnets, steel balls, silicone caps, 4 slot sensors | CHF 20–40 |

"To price" items get priced when their phase starts; prices move.

## 8. Risks and the test that retires each

| Risk | Retired by |
|---|---|
| Pens dry out between drawings | 1A pen test (caps; or a pressurised ballpoint) |
| Stacked lines soak or pill the paper | 1A stack test, which sets the ink cap |
| Paper roll drifts or curls | 1B paper rig |
| Too loud for a living room | 1C noise baseline, checked again at the Phase 5 gate |
| The kit arrives incomplete or faulty | drawing as delivered (Phase 2, step 4), before anything is converted |
| The kit's lighter 2020 frame is too flexible | the reference square (Phase 2, step 4) and the Phase 2 gate; the fallback is PlotteRXY ([`plotterxy-mechanics.md`](docs/research/plotterxy-mechanics.md)) |
| Gravity: carriage creeps, pen pressure changes | Phase 3 gate |
| Replay lands off target | Phase 4 gate |
| Pen changer misses or drops pens | Phase 6 gate |

## 9. Open decisions

- **The box.** The IKEA BESTÅ is too small for the kit. A bought box
  that fits (Phase 5 gives the inside it needs), or the own frame on
  the plotter's aluminium frame (Phase 5, route B). Decide after
  Phase 4, once the paper rolls' place is known.
- **Which way the gantry beam runs.** The photos from Phase 2 show it.
  If the beam runs across the long side, hanging the kit landscape
  puts it vertical, as §2 prefers. If it runs along the long side, the
  beam hangs on the belts while drawing: the motors hold it while
  powered, and parking at the bottom stop holds it when they are off.
  Hanging the kit portrait instead would turn the picture too, and the
  paper would then run along the long side, on a 29.7 cm roll.
- **Pen pressure upright.** The seller has not said whether a spring or
  the slide's own weight presses the pen down; assembly shows it. If
  weight, a light spring is added in Phase 3.
- **The 12 V in the finished frame.** After a power cut (from Phase 4 on),
  and at every start with one supply for everything (Phase 5), the
  drivers have 12 V while the Pi still boots, against §6.4, rule 8. The
  shield's pull-up and GPIO 5 should keep the drivers off until the
  bridge takes over. Test it before relying on it, with the motors
  connected: cold starts, a reboot and a shutdown with the 12 V on. Do it
  before Phase 4's gate with the DRV8825s, and again in Phase 5 with the
  TMC2209s. If a motor moves, the Pi has to switch the motors' 12 V
  itself.
- **Mat colour.** Black or white, the classic gallery look; it may
  follow the box.
- **Panels and finish (own frame).** Poplar plywood (lightest, paintable
  or veneered) or aluminium composite (a modern, flat look, cut by a
  sign maker). The look is yours.
- **Glazing (own frame).** Anti-reflective acrylic is the default; glass
  looks a little crisper but weighs about 1 kg more and can shatter.
- **Lighting.** Edge LEDs make the drawing visible at night, but need
  hiding too.
