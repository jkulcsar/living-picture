# Runtime benchmark: TypeScript on Node 22 against Rust, on the Pi 1

Which language should the frame service run in on the Raspberry Pi 1 B+
(ARMv6, 700 MHz, one core, 426 MB)? Node 22 is the last Node line built for
ARMv6 (unofficial builds); Rust cross-compiles to it. This benchmark runs
the same six tasks the frame service will do, written once in each
language, on mock data, and compares time, CPU and memory.

Both sides compute the same numbers. Every task prints a checksum, and the
driver checks the two languages agree. Compute tasks run three times inside
one process and report the first run (a fresh start) and the best (a
service that has been running). An independent review (2026-12-03) checked
both implementations for fairness; its findings are applied: no closures
writing captured numbers in TypeScript's hot loops, 32-bit integers in
Rust's encoder (the Pi 1 has no 64-bit integer instructions), warm and cold
launches timed from a "listening" line, CPU per request after a warm-up,
and each program's own peak memory.

## The tasks

| Task | Stands for | Size on the Pi |
|---|---|---|
| `startup` | starting the service and answering the app: time until `/api/status` first answers, CPU per request, memory | one JSON status document |
| `journal` | rebuilding the frame's state from its journal at boot | 100,000 JSON lines |
| `plan` | the look-ahead motion plan of a drawing | 200 paths × 300 points (about 75 m of line) |
| `encode` | turning that plan into CoreXY step records at 1/8 microsteps | 7.6 million records (30 MB), a 42-minute drawing |
| `flow` | a generator computing on the Pi (sweeps, streamlines) | 1,000 particles × 200 RK4 steps |
| `stream` | playing a drawing: records streamed to the bridge at 5,000 records/s, with the bridge's flow control | 200,000 records, 40 s |

## The specification both implementations follow

**Random numbers.** xorshift32 on an unsigned 32-bit state:
`x ^= x << 13; x ^= x >> 17; x ^= x << 5`; a float is `x / 2^32`.
`round(v)` means `floor(v + 0.5)` in both languages.

**The drawing** (`seed` 1). Area W = 420, H = 297 mm. For each path: start
at `x = 10 + r()·(W − 20)`, `y = 10 + r()·(H − 20)`; direction
`(r() − 0.5, r() − 0.5)` normalised (if its length is below 1e-9, use
(1, 0)). For each further point: `k = (r() − 0.5)·0.6`; direction
`(dx − dy·k, dy + dx·k)` normalised; `step = 0.5 + r()·1.5`; move by
direction × step; if `x` leaves [5, W − 5], flip `dx` and clamp `x`;
likewise `y` in [5, H − 5]. Only `+ − × ÷ √` are used, so both languages
produce the same bits.

**The plan.** Pen down: v = 50 mm/s, a = 200 mm/s², junction deviation
0.05 mm. Pen up: v = 60 mm/s, a = 400 mm/s², rest to rest. The pen starts
at (0, 0). Each path is preceded by a pen-up travel move to its start
(skipped if shorter than 1e-9 mm) and a 0.12 s pen-down dwell, and
followed by a 0.12 s pen-up dwell. Within a path:
- junction speed² between segments i−1 and i: `c = −(u₍i−1₎·u₍i₎)`,
  `s = √(0.5·(1 − c))`; if `s > 0.999999` then v²max, else
  `min(v²max, a·0.05·s / (1 − s))`; zero at both ends of the path;
- backward pass `v²[i] = min(v²[i], v²[i+1] + 2·a·L[i])`, from the end;
  forward pass `v²[i+1] = min(v²[i+1], v²[i] + 2·a·L[i])`, from the start;
- per segment: `vp² = min(v²max, (2·a·L + v0² + v1²)/2)`,
  `s_acc = (vp² − v0²)/(2a)`, `s_dec = (vp² − v1²)/(2a)`,
  `s_cr = max(0, L − s_acc − s_dec)`, `t_acc = (vp − v0)/a`,
  `t_dec = (vp − v1)/a`, `t_cr = s_cr/vp`.

The checksum is the total time and the sum of all `vp`.

**The encoding.** 40 steps/mm (1/8 microsteps, GT2 belt, 20-tooth pulley).
CoreXY: motor A follows `40·(x + y)`, motor B `40·(x − y)`, both starting
at step 0. For each segment and each motor: the target step is
`round(c1)`, where `c1` is the coordinate at the segment's end; step j of
the n steps from the current step m0 happens where the coordinate passes
`m0 ± (j − 0.5)`, at `s = L·(c − c0)/(c1 − c0)`, clamped to [0, L]. Time
along the segment:
- `s ≤ s_acc`: `t = (√(v0² + 2·a·s) − v0)/a`;
- `s ≤ s_acc + s_cr`: `t = t_acc + (s − s_acc)/vp`;
- else: `t = t_acc + t_cr + (vp − √(max(0, vp² − 2·a·sd)))/a`, with
  `sd = s − s_acc − s_cr`.

The absolute time becomes a tick of 50 µs: `round(t·20000)`. A motor
never steps twice in one tick: a clash moves its step to the next tick.
The two motors' steps are merged in tick order; steps of A and B in the
same tick share a record. A record is
`(dt µs as u16 LE, step mask, direction mask)`: bit 0 is A and bit 1 is B,
and the direction mask carries both motors' current directions (1 =
forward). A gap above 65,500 µs is first filled with `(65500, 0, dir)`
keep-alive records. The checksum is the record count, the sum of all dt,
and FNV-1a (32-bit) over the bytes.

**The journal.** `run.py` writes 100,000 JSON lines: per picture
`picture_added` (id, family, params {n, m, spacing}, seed),
`drawing_started`, 200–499 `path_done` (id, index, ms),
`drawing_finished`, `paper_advanced` (mm), and a `powered_on` every 50
pictures. Folding them gives per-picture state; the checksum is the
picture count, the total of finished paths, the sum of ms, the finished
count, the paper length and the number of power-ons.

**The flow.** 1,000 particles on a ring of radius 60–120 mm around
(210, 148.5), carried by RK4 (dt = 0.05) through a Lamb–Oseen vortex
(Γ = 8,000, core 20 mm) plus 12 stream-function waves
`ψ = A·sin(kx·x + ky·y + φ)`. This one uses `exp` and `cos`, whose last
bits differ between libraries, so its checksum (the sums of the final
coordinates) is compared to 1e-6.

**The stream.** `mock_bridge.py` speaks the bridge protocol (`protocol.py`
copied from retraject's bridge): HELLO with 1,024-record chunks and a
buffer of 6, then it "plays" each chunk for n / 5,000 s and ACKs it. The
TypeScript side uses retraject's `BridgeClient` (`src/hardware/socket.ts`),
unchanged; the Rust side is a client of the same protocol on
tokio-tungstenite. Measured: the client's CPU share while it streams.

## Running it

```sh
bench/runtime/build.sh            # TypeScript bundle + Rust for the Mac and the Pi 1
bench/runtime/deploy.sh arm32v6-01
ssh arm32v6-01 'cd ~/lp-bench && python3 run.py --node ~/opt/node-v22.23.5-linux-armv6l/bin/node'
```

`python3 run.py --mac` runs the same on the Mac, for reference and to
check the checksums quickly.

## Results (2026-12-03)

**On the Pi 1 B+** (Node 22.23.5 with V8 12.4, Rust 1.100; pigpiod running,
as it will on the frame). Times are the warm best of three runs inside one
process; `results-armv6l.json` has every figure.

| Task | TypeScript (Node 22) | Rust | Node takes |
|---|---|---|---|
| Start the service: launch to first answer (warm; cold: 9.4 s against 0.06 s) | 8.9 s | 0.05 s | 166× longer |
| Answer the app: CPU per status request | 3.6 ms | 1.2 ms | 3× more |
| Service memory after 6,000 status requests (at start: 48 MB against 2.6 MB) | 56 MB | 2.6 MB | 21× more |
| Rebuild state from the 100,000-line journal | 9.8 s | 2.4 s | 4.1× longer |
| Plan a 75 m drawing | 1.2 s | 0.15 s | 7.7× longer |
| Encode it: 7.6 million step records | 19.7 s (peak 168 MB) | 7.3 s (peak 68 MB) | 2.7× longer |
| Flow generator | 11.5 s | 6.4 s | 1.8× longer |
| Connect to the bridge | 7.1 s | 0.03 s | 255× longer |
| CPU while streaming 5,000 records/s, warm | 19 % | 0.8 % | 24× more |

What decides it:
- **Streaming.** At 5,000 records/s the bridge itself needs most of the single
  core to build its waves. A Node player would take a fifth of it; a Rust
  player under 1 %.
- **Starting.** Node needs about 9 s to start a service and 7 s more to open
  its first WebSocket; Rust needs a twentieth of a second. After a power cut,
  that is the difference between resuming at once and a long pause.
- **Memory.** 48 MB at start and 56 MB after serving, against 2.6 MB, on a
  machine with 426 MB.
- **Computing.** Rust is 1.8–7.7× faster; the gap is smallest where the work
  is mostly `cos`, `exp` and square roots, which the Pi 1's VFPv2 floating
  point unit does slowly in either language.

**In the browser, on the Mac** (V8 in Node 24, the same engine as Chrome):
the Rust library compiled to WebAssembly (82 KB) against the TypeScript
version, with native Rust for reference. Warm best of three.

| Task | TypeScript | Rust → WASM | Rust native |
|---|---|---|---|
| Plan | 5.5 ms | 1.3 ms | 0.5 ms |
| Encode | 104 ms | 82 ms | 73 ms |
| Flow | 128 ms | 103 ms | 52 ms |

**Same bits everywhere, for the planner and the encoder.** Every checksum
agrees between TypeScript, WASM and native Rust, on the Mac and on the Pi:
for the plan and the encoding, the same FNV hash over 7.6 million records.
The flow generator's sums agree too, but they prove less than they seem:
they are two sums of final coordinates, compared to 1e-6, and a review
(2026-12-04) found them unchanged when 5 % of the `cos` and `exp` results
were changed by one bit. The results files hold only the platform maths
variant. Bit-identity for `cos`, `exp` and the like is therefore expected
by construction from the pure-Rust `libm` crate, which the engine uses, and
the engine's golden test (`PLAN.md` §3) is what will show it.

**The flow with `libm` (S1, 2026-12-04).** The `flow-libm` task is the
flow with every `cos` and `exp` through `libm` instead of the platform's
maths, run side by side with `flow`, release builds:

```sh
ssh arm32v6-01 'cd ~/lp-bench && for t in flow flow-libm; do nice -n 10 ./lp-bench $t 1000 200; done'
for t in flow flow-libm; do ./dist/lp-bench-mac $t 1000 200; done
```

| Machine | `flow` (glibc's or Apple's maths) | `flow-libm` |
|---|---|---|
| arm32v6-01 (Pi 1 B+) | 6.0 s | 5.7 s |
| Mac mini | 49 ms | 58 ms |

So `libm` costs nothing on the Pi 1 and a little on the Mac. (The 6.4 s
above is an earlier run of the same `flow`.) The engine's golden test then
showed the bits agree: `crates/engine/README.md`.

**Not measured here:** a real browser on a phone (Node's V8 stands in for
Chrome); Safari's JavaScriptCore; and the real bridge with real motors,
which this benchmark replaces with `mock_bridge.py`.

**Also found:** `BridgeClient.run()` takes the whole drawing as an array of
tuples. A 7.6-million-record drawing in that form would not fit in the Pi
1's memory, so the real player must stream records from the file in chunks.

**Found in review (2026-12-04):** the encoder here produces 96 records with
a gap of 0 µs among the 7.6 million. They occur where one motor's first step
in a segment falls on the same tick as the other motor's last step in the
segment before. The real bridge refuses any record under 30 µs and ends the
run with a fault. Both stream clients lift gaps under 50 µs to 50 µs, and
the mock bridge does not read records, so the benchmark never showed it.
The engine's encoder must merge same-tick steps across segment boundaries
too (`PLAN.md` §3).

## The record-rate test (2026-12-04)

The same Rust binary carries three more tasks for `PLAN.md` S4a:
- `serve-load`: the frame's web server next to the bridge, with the status
  document, a large file and uploads synced to the SD card, over HTTPS
  (rustls with ring, ChaCha20 preferred) or plain http;
- `rate-stream`: plays a records file through the real bridge and checks
  the bridge's step counts against the file's;
- `tls-bench`: TLS handshakes and bulk encryption in memory.

```sh
bench/runtime/record_rate.sh arm32v6-01 smoke              # 400,000 records, about 2 minutes
NICE=10 BRIDGE_RT=1 bench/runtime/record_rate.sh arm32v6-01 full   # the whole 42-minute drawing
```

The script runs the bridge copy from `pi/bridge/` on port 8766 with the
installed bridge's configuration and leaves the installed service alone.
The runs and what they showed are in [`results-rate/`](results-rate/README.md).

TLS on the Pi 1, measured with `tls-bench`:
- a full TLS 1.3 handshake, client and server in one process, takes
  134 ms (P-256 certificate, X25519);
- with ring, ChaCha20-Poly1305 runs at about 6 MB/s in each direction and
  AES-128-GCM at about a quarter of that;
- the system's OpenSSL 3.5 does 23 MB/s with ChaCha20, so a faster crypto
  backend is worth choosing for the frame service.
