# The bench: driving real motors from the page

This module is the browser's end of the loop the 1997 thesis closed on a
DOS PC: a planned motion leaves the computer as step pulses and turns real
stepper motors. The division of labour is the same as in 1997. Then the PC
computed every step's time (the Time Constant Array) and the 8253 timer
interrupt pulsed the parallel port. Now the browser computes every step's
time, and a Raspberry Pi 1's DMA engine pulses its GPIO pins. **The browser
owns the math; the Pi owns the time.**

The design and its reasons are in retraject's
[`HARDWARE.md`](https://github.com/jkulcsar/retraject/blob/b1ed0bf/HARDWARE.md) §2–5;
this document describes what was built and how a run goes. It was copied
from retraject ([`FROM_RETRAJECT.md`](../../FROM_RETRAJECT.md)), whose
robot page, `robot.html` with `panel.ts`, drives the bench.

## 1. Where everything runs

```
 Mac (development machine)                 Pi 1 B+ "arm32v6-01", 192.168.10.106
┌─────────────────────────────┐          ┌───────────────────────────────────────────┐
│ Vite dev server             │          │ service retraject-bridge (Python)         │
│   only serves the page ──┐  │          │   /opt/retraject-bridge/bridge.py         │
│                          ▼  │          │  ┌──────────────────┐  ┌───────────────┐  │
│ Browser: robot.html         │          │  │ WebSocket server ├─►│ wave builder  │  │
│  planner   joint angles     │  WiFi    │  │ :8765, 1 client  │  │ records →     │  │
│  encode.ts angles → steps   │  ws://   │  └──────────────────┘  │ pin on/off    │  │
│  socket.ts ─────────────────┼────────► │                        └──────┬────────┘  │
│            ◄────────────────┼───────── │                               ▼           │
│  panel.ts "4 · Bench"       │ HELLO,   │ service pigpiod: DMA engine plays the     │
│  3D robot follows the same  │ ACK,     │ waves on a hardware clock, µs-exact       │
│  timeline                   │ DONE     └──────────────────┬────────────────────────┘
└─────────────────────────────┘                             │ GPIO 17/27 · 22/23 · 24/25
                                                            │ (STEP/DIR for X·Y·Z), 5 = EN
                                                            ▼
                                        CNC Shield V3 → 3× DRV8825 → 3× NEMA17
                                                            ▲ 12 V
```

| Piece | Runs on | What it does |
|---|---|---|
| Vite dev server | the Mac (`npm run dev`) | Serves the page's files over `http://localhost`. It is not in the motors' path: once the page has loaded, the browser talks to the Pi directly. |
| `robot.html` and this module | the browser | Plans the motion, turns it into step records, streams them to the Pi, checks the result. |
| `retraject-bridge` | the bench Pi, a systemd service | WebSocket in, pigpio waves out. Installed in `/opt/retraject-bridge`, configured by `/etc/retraject-bridge.toml` (pins, port, buffers), started at boot after pigpiod. Source and install notes: retraject's [`pi/bridge/README.md`](https://github.com/jkulcsar/retraject/blob/master/pi/bridge/README.md). This repository's copy, which grows into version 2, is [`pi/bridge/`](../../pi/bridge/README.md). |
| `pigpiod` | the bench Pi, a systemd service | Owns the DMA engine and the GPIO registers. The bridge talks to it over its local socket. The DMA engine flips the pins on a hardware clock, which is why a Pi running Linux, which is not real-time, still places every step to the microsecond. |
| CNC Shield V3 with DRV8825 drivers | the bench | Turns step and direction pulses into coil currents. Pin table: [`HARDWARE.md`](https://github.com/jkulcsar/retraject/blob/b1ed0bf/HARDWARE.md) §4.1. |

## 2. The files

| File | What it is |
|---|---|
| `protocol.ts` | The bridge's frames, encoded and decoded byte for byte as `pi/bridge/protocol.py` does. Byte layout: [`pi/bridge/PROTOCOL.md`](../../pi/bridge/PROTOCOL.md). |
| `encode.ts` | Planned motion in, records out: a record is (µs to wait, which motors step, which way), the descendant of the 1997 `bCommByte` that packed three motors' step and direction bits for LPT1. |
| `socket.ts` | `BridgeClient`: connect, wait for HELLO, stream one run under the bridge's flow control, collect DONE; `compareDone` checks DONE against the plan. |
| `panel.ts` | The robot page's "4 · Bench — real motors" folder. |
| `*.test.ts` | §7. |

## 3. A run, click by click

**connect.** The browser opens a WebSocket to the bridge address, by
default `ws://192.168.10.106:8765`. The bridge answers with HELLO: protocol
version 1, 3 motors, chunks of up to 1,024 records, a buffer of 6 chunks,
at least 30 µs between records. The bridge serves one host at a time; a
second one is refused as busy.

**check plan.** Runs in the browser only; nothing moves. The encoder turns
the current plan into records (§4) and the panel shows their number, the
duration, the peak record rate against the Pi 1's limit, and each motor's
step count and net steps. For the sample path: 4,106 records, 6.66 s, a
peak of 1,210 records/s; motors X, Y and Z take 1,956, 2,400 and 2,844
steps, each ending where it started.

**run on the motors.** The panel refuses a plan that is too fast (§4), then
`BridgeClient.run` holds this conversation with the bridge:

```
CHUNK 0 … CHUNK w-1 → START → (ACK → CHUNK)* → STOP → DONE
```

- The browser sends chunks until 5 of them are waiting on the Pi, one less
  than the Pi's buffer, then START.
- On START the Pi switches the drivers on (EN low), waits 2 ms for them to
  wake, and starts playing. It builds the records into pigpio waves of at
  most half a second each and keeps two queued back to back, so the DMA
  engine never runs dry between them.
- Each time the Pi has built a chunk into waves it sends ACK, and the
  browser sends the next chunk. After the last chunk the browser sends
  STOP: play the rest, then report. A plan of five chunks or fewer, like
  the sample path, is on the Pi before START, and STOP follows the chunks
  at once.
- The panel shows the progress in chunks.

**DONE.** When the last wave has played, the Pi reports the steps each
motor actually took and its net steps, then switches the drivers off. The
panel compares them with the plan and shows MATCH or MISMATCH per motor;
this is the Phase 0 gate's check, run on every run. If the run did not
finish (an e-stop or a fault mid-run), DONE says the position is not
exact, and the panel says to re-home.

## 4. From joint angles to records

**Units.** Each motor follows one joint of the plan (J1, J2, J3 drive X, Y,
Z by default). A joint's angle becomes motor steps through
`stepsPerRadian(stepsPerRev, microsteps, ratio)`: on the bench, 200 full
steps × 1/16 microstepping = 3,200 steps per motor turn, and ratio 1 lets
the motor shaft stand in for the joint.

**Rest-to-rest paths** go through the 1997 quantizer itself,
`quantizeSegment` from [`src/stepper`](../stepper/README.md), with per-step
timing on its 20 kHz grid: the bench plays exactly the pulse train the
stepper explorer draws. Positions are counted on an absolute step grid
from the path's start: each segment's step count is the difference of its
rounded endpoints, so per-segment rounding cannot drift, and a path that
returns to its first waypoint returns every motor to the exact step it
started on.

**Other plans** (blended vias, Cartesian line moves) have no segments to
quantize. `encodeSampled` asks the plan where each joint is on the same
20 kHz grid and steps each motor towards its rounded target, at most one
step per tick.

**Merging.** The three motors' step times become one record stream:

- Steps of different motors closer than 30 µs share one record.
- One motor's own steps never share a record; a clash moves the later step
  later.
- A gap longer than a record's 16-bit wait (65 ms) is bridged with
  step-free keep-alive records: the 1997 NQPD+1 "no pulse" trick, reborn.

**Too fast.** The panel refuses two kinds of plan:

- *Saturated:* a motor needs more steps than the grid can time. Slow the
  plan or lower the ratio.
- *Above the Pi 1's record rate:* the Pi 1 builds waves for about 5,000
  records/s. On the bench, one motor at 6,000 steps/s used 79–92 % of each
  wave's play time just to build the next one. A plan above the limit
  would starve the DMA engine mid-run.

## 5. The screen and the motors in step

The panel starts the 3D robot's replay at the moment START goes out; the
motors begin within a few milliseconds. From then on both follow the same
timeline. Nothing reads the motors' positions back: the system is open
loop, as in 1997. The screen and the motors agree because the Pi plays
the timeline with microsecond timing, and DONE confirms afterwards that
every step was played.

## 6. Safety

- **e-stop** sends ESTOP: the Pi stops the wave, pulls every step and
  direction pin low and switches the drivers off. The run still ends with
  a DONE (status estop).
- **Connection lost:** if the WiFi drops or the tab closes during a run,
  the bridge stops by itself, the same way.
- **Records late:** if the browser falls behind and the Pi runs out of
  waves, it stops and reports an underrun rather than play a gap.
- **Between runs** the drivers are off: the motors hold no torque, and the
  shafts turn freely by hand.

The bridge's own safety behaviour is in
[`pi/bridge/README.md`](../../pi/bridge/README.md).

## 7. Why it needs `npm run dev`

The bridge speaks plain `ws://`, and a page served over https, like the
public site on GitHub Pages, is not allowed to open an unencrypted
connection. A page served from `http://localhost` is, so the bench runs
from the explorer started locally with `npm run dev`. Any computer on the
Pi's network can do it that way. Chrome may ask once for permission to
reach devices on the local network.

## 8. What the tests prove

- **`protocol.test.ts`:** every frame matches the bytes `protocol.py`
  produces, including the sequence wrap at 65,536, signed net steps in
  DONE, and rejected frames of the wrong type or length.
- **`encode.test.ts`:**
  - A closed path brings every motor home, and the step counts DONE must
    report match the records.
  - Each motor gets exactly the steps between its rounded waypoints, with
    its own steps at least 30 µs apart and its staircase within 3 steps of
    the planned curve throughout.
  - The absolute grid prevents rounding drift.
  - Inverted motors, keep-alive records, a joint the plan doesn't have,
    and saturation (which still ends on target).
  - The sampled encoder agrees with the segment encoder on rest-to-rest
    motion.
  - The merge rules and the peak-rate measure.
- **`socket.test.ts`:** against a fake bridge that enforces the real one's
  rules (chunk order, at most the announced chunks waiting): a run under
  flow control, e-stop on abort, a dropped connection, a busy bridge, and
  records checked against HELLO before anything is sent.
- **`bridge.live.test.ts`:** a taught three-joint path played on the real
  Pi. It is skipped unless `BRIDGE_URL` is set:

  ```sh
  BRIDGE_URL=ws://192.168.10.106:8765 npx vitest run src/hardware/bridge.live.test.ts
  ```

  With the 12 V unplugged nothing moves, but the Pi still plays and counts
  every step. On 2026-12-03 it played 2,295 records in 5.15 s, every
  motor's count exactly as planned.
