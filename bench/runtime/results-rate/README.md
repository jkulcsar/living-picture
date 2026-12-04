# Record-rate test: the runs of 2026-12-04

`../record_rate.sh` plays the benchmark's 42-minute drawing (7,617,673 step
records at 1/8 microsteps, two motors) through the bridge on arm32v6-01,
while the test server on the Pi answers a status request every second from
the Mac, each on a new connection, and receives or sends a 5 MB file at
intervals. The 12 V supply was off: the Pi's load doesn't depend on it. See
`PLAN.md` §7 for what the results decided.

**The measure that matters** is how much motion is still queued when the
bridge hands pigpio its next wave. Below zero, the queue had already run dry
and the motors stopped for that long. The bridge's original "busiest wave"
share (build time over play time) misleads: a short wave inflates it without
any risk. The bridge copy in `pi/bridge/` logs both.

| Run | Bridge | Web server and stream client | Records | Hand-overs under 100 ms | Worst (ms queued) | Average build load |
|---|---|---|---|---|---|---|
| `smoke-20261204-081319` | installed v1, not instrumented | nice 0, https | 400,000 | not measured | not measured ("busiest wave" 208 %) | not measured |
| `smoke-20261204-081816` | copy, normal priority | nice 0, https | 400,000 | 23 of 276 | −419 | 37 % |
| `smoke-https-nice10-…082144` | copy, normal priority | nice 10, https | 400,000 | 4 of 276 | −89 | 35 % |
| `smoke-http-nice10-…082509` | copy, normal priority | nice 10, plain http | 400,000 | 10 of 276 | −189 | 38 % |
| `full-https-nice10-…082816` | copy, normal priority | nice 10, https | 7,617,673 | 81 of 5,180 (24 below zero) | −200 | 39 % |
| `full-https-nice10-rt-…091130` | copy, real-time (SCHED_FIFO 50) from 195 s | nice 10, https | 7,617,673 | 4 of 5,180, all before the switch | +62 | 28 % |

Every run completed with the bridge's step counts matching the file exactly.

- **Transfers are not the main cause.** In the full run at normal priority,
  76 of the 81 thin hand-overs came outside the transfers. They came in the
  fastest stretches, where a wave hits the 3,600-pulse cap after about
  400 ms and the Python bridge needs 350–480 ms to build it.
- **Real-time priority removes them.** After the switch: none, the busiest
  wave at 84 % of its play time, and status requests no slower (0.36 s on
  average against 0.41 s).
- **Caveats:**
  - The first smoke run's stream result was lost to a cleanup bug; the
    bridge's log confirms 400,000 records with exact counts.
  - At about 1,280 s into the first full run, an ssh login from the Mac
    caused three of its thin hand-overs.
  - From 08:21 to 09:54 the harness's cleanup had also stopped the
    installed bridge service (idle, so no effect on the numbers). The
    script now tracks its own processes by pid.

Files per run:
- `stream.json`: the stream client's result, with the bridge's counts
  against the file's;
- `bridge.log`: the bridge's log, including every thin hand-over;
- `vmstat.txt`: the CPU every 5 s;
- `status.txt`: each status request's time, code and latency;
- `transfers.txt`: the 5 MB transfers;
- `serve-stats.json`: the test server's handshakes and CPU;
- `pi.txt`: the Pi's state.
