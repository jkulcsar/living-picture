#!/usr/bin/env python3
"""Runs every task in both languages, checks that their checksums agree, and prints
a table. Measures wall time, the task's own time, CPU time and peak memory.

On the Pi:   python3 run.py --node ~/opt/node-v22.23.5-linux-armv6l/bin/node
On the Mac:  python3 run.py --mac
"""
from __future__ import annotations

import argparse
import http.client
import json
import os
import platform
import socket
import statistics
import subprocess
import sys
import tempfile
import time

HERE = os.path.dirname(os.path.abspath(__file__))
LINUX = sys.platform.startswith("linux")
FAMILIES = ["chladni", "cylinder", "karman", "bohm", "harmonograph", "curl", "sweeps"]


# ---------- the journal ----------
def write_journal(path: str, lines: int) -> None:
    t = 1_764_000_000_000
    n = 0
    i = 0
    with open(path, "w") as f:
        def put(e: dict) -> None:
            nonlocal n, t
            t += 997
            f.write(json.dumps({"type": e.pop("type"), "t": t, **e}, separators=(",", ":")) + "\n")
            n += 1
        while n < lines:
            pid = f"p{i:05d}"
            if i % 50 == 0:
                put({"type": "powered_on"})
            put({"type": "picture_added", "id": pid, "family": FAMILIES[i % 7],
                 "params": {"n": i % 7 + 1, "m": (i * 3) % 11 + 2, "spacing": 1.5 + (i % 10) / 4},
                 "seed": i * 7919 % 100000})
            put({"type": "drawing_started", "id": pid})
            for k in range(200 + (i * 37) % 300):
                put({"type": "path_done", "id": pid, "index": k, "ms": 800 + (k * 131 + i) % 4000})
            put({"type": "drawing_finished", "id": pid})
            put({"type": "paper_advanced", "mm": 310.5})
            i += 1


# ---------- measuring one process ----------
def run_once(cmd: list[str]) -> dict:
    """Wall and CPU time and peak memory of one run, plus the JSON line it printed."""
    with tempfile.TemporaryFile() as err:
        t0 = time.perf_counter()
        p = subprocess.Popen(cmd, stdout=subprocess.PIPE, stderr=err)
        out = p.stdout.read()
        _, status, ru = os.wait4(p.pid, 0)
        wall = time.perf_counter() - t0
        p.returncode = os.waitstatus_to_exitcode(status)
        if p.returncode != 0:
            err.seek(0)
            raise RuntimeError(f"{' '.join(cmd)} failed:\n{err.read().decode(errors='replace')}")
    line = json.loads(out.decode().strip().splitlines()[-1])
    # wait4's peak survives execve, so on Linux it would include this driver's own
    # memory; the program's VmHWM is its real peak.
    rss_kb = line.get("hwm_kb") or (ru.ru_maxrss if LINUX else ru.ru_maxrss // 1024)
    return {"wall": wall, "cpu": ru.ru_utime + ru.ru_stime, "rss_kb": rss_kb, **line}


def proc_cpu(pid: int) -> float:
    """CPU seconds used by a process: schedstat's nanoseconds on Linux, ps on macOS."""
    if LINUX and os.path.exists(f"/proc/{pid}/schedstat"):
        with open(f"/proc/{pid}/schedstat") as f:
            return int(f.read().split()[0]) / 1e9
    if LINUX:
        with open(f"/proc/{pid}/stat") as f:
            fields = f.read().rsplit(")", 1)[1].split()
        return (int(fields[11]) + int(fields[12])) / os.sysconf("SC_CLK_TCK")
    out = subprocess.run(["ps", "-o", "time=", "-p", str(pid)], capture_output=True, text=True).stdout.strip()
    m, s = out.split(":")
    return int(m) * 60 + float(s)


def proc_rss_kb(pid: int) -> int:
    if LINUX:
        with open(f"/proc/{pid}/status") as f:
            for line in f:
                if line.startswith("VmRSS:"):
                    return int(line.split()[1])
    return int(subprocess.run(["ps", "-o", "rss=", "-p", str(pid)], capture_output=True, text=True).stdout)


def wait_port(port: int, timeout: float = 60) -> None:
    end = time.perf_counter() + timeout
    while time.perf_counter() < end:
        try:
            socket.create_connection(("127.0.0.1", port), timeout=1).close()
            return
        except OSError:
            time.sleep(0.01)
    raise RuntimeError(f"nothing listening on {port}")


# ---------- tasks ----------
def launch(cmd: list[str], port: int) -> tuple[subprocess.Popen, float, float]:
    """Start the server; return it, the time until it says "listening", and until
    its first answer."""
    t0 = time.perf_counter()
    p = subprocess.Popen(cmd + ["serve", str(port)], stdout=subprocess.PIPE, stderr=subprocess.DEVNULL)
    line = p.stdout.readline().decode().strip()
    if line != "listening":
        p.kill()
        raise RuntimeError(f"server said {line!r} instead of listening")
    listening = time.perf_counter() - t0
    c = http.client.HTTPConnection("127.0.0.1", port, timeout=10)
    c.request("GET", "/api/status")
    c.getresponse().read()
    c.close()
    return p, listening, time.perf_counter() - t0


def stop(p: subprocess.Popen) -> None:
    p.terminate()
    p.wait()


def bench_startup(cmd: list[str], port: int, warm_launches: int = 5, warmup: int = 3000,
                  requests: int = 3000) -> dict:
    """One cold launch, then warm launches (files cached) for the median, then the
    last server answers `warmup` requests before `requests` are measured."""
    p, cold_listen, cold_first = launch(cmd, port)
    stop(p)
    listens, firsts = [], []
    for i in range(warm_launches):
        p, listening, first = launch(cmd, port)
        listens.append(listening)
        firsts.append(first)
        if i < warm_launches - 1:
            stop(p)
    try:
        rss_idle = proc_rss_kb(p.pid)
        c = http.client.HTTPConnection("127.0.0.1", port, timeout=10)
        for _ in range(warmup):
            c.request("GET", "/api/status")
            c.getresponse().read()
        cpu0 = proc_cpu(p.pid)
        t1 = time.perf_counter()
        size = 0
        for _ in range(requests):
            c.request("GET", "/api/status")
            size = len(c.getresponse().read())
        elapsed = time.perf_counter() - t1
        cpu = proc_cpu(p.pid) - cpu0
        c.close()
        return {"cold_listen_s": cold_listen, "cold_first_s": cold_first,
                "warm_listen_s": statistics.median(listens), "warm_first_s": statistics.median(firsts),
                "us_per_request": elapsed / requests * 1e6, "server_cpu_us_per_request": cpu / requests * 1e6,
                "rss_idle_kb": rss_idle, "rss_kb": proc_rss_kb(p.pid), "body_bytes": size}
    finally:
        stop(p)


def median_run(cmd: list[str], repeats: int) -> dict:
    runs = [run_once(cmd) for _ in range(repeats)]
    best = runs[0]
    return {
        "wall_s": statistics.median(r["wall"] for r in runs),
        "cpu_s": statistics.median(r["cpu"] for r in runs),
        "rss_kb": max(r["rss_kb"] for r in runs),
        "ms": {k: statistics.median(r["ms"][k] for r in runs) for k in best["ms"]},
        "v8": best.get("v8"),
        "check": best["check"],
        "runs": len(runs),
    }


def agree(a: dict, b: dict, tol: float) -> bool:
    for k, va in a.items():
        vb = b.get(k)
        if isinstance(va, float) or isinstance(vb, float):
            if abs(va - vb) > tol * max(1.0, abs(va)):
                return False
        elif va != vb:
            return False
    return True


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--mac", action="store_true", help="run on the Mac with the local builds")
    ap.add_argument("--node", default="node")
    ap.add_argument("--bench", default=os.path.join(HERE, "bench.mjs"))
    ap.add_argument("--rust", default=os.path.join(HERE, "lp-bench"))
    ap.add_argument("--repeats", type=int, default=1, help="processes per task; each runs the work 3 times")
    ap.add_argument("--quick", action="store_true", help="small sizes, one run each")
    ap.add_argument("--only", default="", help="comma-separated tasks")
    a = ap.parse_args()
    if a.mac:
        a.bench = os.path.join(HERE, "dist", "bench.mjs")
        a.rust = os.path.join(HERE, "dist", "lp-bench-mac")
    if a.quick:
        a.repeats = 1
    paths, points = (40, 100) if a.quick else (200, 300)
    particles, steps = (200, 50) if a.quick else (1000, 200)
    journal_lines = 10_000 if a.quick else 100_000
    stream_records = 20_000 if a.quick else 200_000
    only = set(a.only.split(",")) if a.only else None
    langs = {"ts": [a.node, a.bench], "rust": [a.rust]}

    work = tempfile.mkdtemp(prefix="lp-bench-")
    journal = os.path.join(work, "journal.jsonl")
    records = os.path.join(work, "records.bin")
    write_journal(journal, journal_lines)

    node_version = subprocess.run([a.node, "--version"], capture_output=True, text=True).stdout.strip()
    pigpiod = subprocess.run(["pgrep", "-x", "pigpiod"], capture_output=True).returncode == 0
    results: dict = {"machine": platform.machine(), "node": a.node, "node_version": node_version,
                     "pigpiod_running": pigpiod, "sizes": {
        "paths": paths, "points": points, "particles": particles, "steps": steps,
        "journal_lines": journal_lines, "stream_records": stream_records}, "tasks": {}}

    def want(t: str) -> bool:
        return only is None or t in only

    out = os.path.join(HERE, f"results-{platform.machine()}.json")
    tolerances = {"flow": 1e-6}

    def save() -> None:
        with open(out, "w") as f:
            json.dump(results, f, indent=1)

    def task(name: str, measure) -> None:
        """Measure one task in both languages; a failure is recorded, not fatal."""
        per: dict = {}
        for i, (lang, cmd) in enumerate(langs.items()):
            print(f"{name} · {lang} …", flush=True)
            try:
                per[lang] = measure(i, cmd)
            except Exception as err:  # noqa: BLE001 - keep the other measurements
                per[lang] = {"error": str(err)[-2000:]}
                print(f"  failed: {str(err)[-300:]}", flush=True)
        if all("check" in per.get(lang, {}) for lang in langs):
            per["agree"] = agree(per["ts"]["check"], per["rust"]["check"], tolerances.get(name, 1e-12))
        results["tasks"][name] = per
        save()

    def stream_run(_i: int, cmd: list[str]) -> dict:
        r = run_once(cmd + ["stream", "ws://127.0.0.1:8799", records, str(stream_records)])
        return {"wall_s": r["wall"], "cpu_s": r["cpu"], "rss_kb": r["rss_kb"],
                "cpu_share": r["cpu"] / r["wall"], "ms": r["ms"], "check": r["check"]}

    if want("startup"):
        task("startup", lambda i, cmd: bench_startup(cmd, 8790 + i, 2 if a.quick else 5, 300 if a.quick else 3000, 300 if a.quick else 3000))
    if want("journal"):
        task("journal", lambda i, cmd: median_run(cmd + ["journal", journal], a.repeats))
    if want("plan"):
        task("plan", lambda i, cmd: median_run(cmd + ["plan", str(paths), str(points)], a.repeats))
    if want("encode"):
        task("encode", lambda i, cmd: median_run(cmd + ["encode", str(paths), str(points)], a.repeats))
    if want("flow"):
        task("flow", lambda i, cmd: median_run(cmd + ["flow", str(particles), str(steps)], a.repeats))
    if want("stream"):
        run_once(langs["rust"] + ["encode", str(paths), str(points), records])
        bridge = subprocess.Popen([sys.executable, os.path.join(HERE, "mock_bridge.py"), "8799", "5000"],
                                  stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, cwd=HERE)
        try:
            wait_port(8799)
            task("stream", stream_run)
        finally:
            bridge.terminate()
            bridge.wait()

    print_table(results)
    print(f"\nwritten {out}")


def print_table(res: dict) -> None:
    rows = []
    t = res["tasks"]

    def row(name: str, task: str, get, unit: str, fmt: str = "{:.1f}") -> None:
        """One table row; a side that failed or lacks the value shows as 'failed'."""
        vals = []
        for lang in ("ts", "rust"):
            try:
                vals.append(get(t[task][lang]))
            except (KeyError, TypeError):
                vals.append(None)
        ts, rs = vals
        cell = lambda v: "failed" if v is None else fmt.format(v) + " " + unit
        ratio = f"{ts / rs:.1f}×" if ts is not None and rs else "–"
        rows.append((name, cell(ts), cell(rs), ratio))

    if "startup" in t:
        row("start: cold launch to first answer", "startup", lambda s: s["cold_first_s"], "s", "{:.2f}")
        row("start: warm launch to first answer", "startup", lambda s: s["warm_first_s"], "s", "{:.2f}")
        row("serve: CPU per request, warm", "startup", lambda s: s["server_cpu_us_per_request"], "µs", "{:.0f}")
        row("serve: memory", "startup", lambda s: s["rss_kb"] / 1024, "MB")
    for task in ("journal", "plan", "encode", "flow"):
        if task in t:
            row(f"{task}: first run", task, lambda s: s["ms"]["first"], "ms", "{:.0f}")
            row(f"{task}: warm (best of 3)", task, lambda s: s["ms"]["best"], "ms", "{:.0f}")
            row(f"{task}: peak memory", task, lambda s: s["rss_kb"] / 1024, "MB")
    if "stream" in t:
        row("stream: connect to the bridge", "stream", lambda s: s["ms"]["connect"], "ms", "{:.0f}")
        row("stream: CPU while playing, warm half", "stream", lambda s: s["ms"]["steadyCpu"] / s["ms"]["steady"] * 100, "%")
        row("stream: CPU while playing, whole run", "stream", lambda s: s["ms"]["playCpu"] / s["ms"]["play"] * 100, "%")
        row("stream: peak memory", "stream", lambda s: s["rss_kb"] / 1024, "MB")
    w = [max(len(r[i]) for r in rows + [("task", "TypeScript (Node)", "Rust", "TS / Rust")]) for i in range(4)]
    head = ("task", "TypeScript (Node)", "Rust", "TS / Rust")
    print(" | ".join(h.ljust(w[i]) for i, h in enumerate(head)))
    print("-+-".join("-" * x for x in w))
    for r in rows:
        print(" | ".join(r[i].ljust(w[i]) if i == 0 else r[i].rjust(w[i]) for i in range(4)))
    agree_line = ", ".join(f"{k}: {'yes' if v.get('agree') else 'NO'}" for k, v in t.items() if "agree" in v)
    print(f"\nchecksums agree: {agree_line}")


if __name__ == "__main__":
    main()
