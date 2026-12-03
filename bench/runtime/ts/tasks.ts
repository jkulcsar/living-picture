// The journal fold, the flow generator, the status server and the stream client.
import { readFileSync } from "node:fs";
import { createServer } from "node:http";
import type { BridgeRecord } from "../../../src/hardware/protocol.ts";
import { BridgeClient } from "../../../src/hardware/socket.ts";
import { xorshift } from "./common.ts";

// ---------- journal ----------

interface Picture {
  family: string;
  params: Record<string, number>;
  seed: number;
  pathsDone: number;
  msTotal: number;
  finished: boolean;
}

type JournalEvent =
  | { type: "picture_added"; t: number; id: string; family: string; params: Record<string, number>; seed: number }
  | { type: "drawing_started"; t: number; id: string }
  | { type: "path_done"; t: number; id: string; index: number; ms: number }
  | { type: "drawing_finished"; t: number; id: string }
  | { type: "paper_advanced"; t: number; mm: number }
  | { type: "powered_on"; t: number };

export function foldJournal(file: string) {
  const text = readFileSync(file, "utf8");
  const pictures = new Map<string, Picture>();
  let drawing: string | null = null;
  let paperMm = 0;
  let powerOns = 0;
  for (const line of text.split("\n")) {
    if (!line) continue;
    const e = JSON.parse(line) as JournalEvent;
    switch (e.type) {
      case "picture_added":
        pictures.set(e.id, { family: e.family, params: e.params, seed: e.seed, pathsDone: 0, msTotal: 0, finished: false });
        break;
      case "drawing_started":
        drawing = e.id;
        break;
      case "path_done": {
        const p = pictures.get(e.id);
        if (p) {
          p.pathsDone++;
          p.msTotal += e.ms;
        }
        break;
      }
      case "drawing_finished": {
        const p = pictures.get(e.id);
        if (p) p.finished = true;
        drawing = null;
        break;
      }
      case "paper_advanced":
        paperMm += e.mm;
        break;
      case "powered_on":
        powerOns++;
        break;
    }
  }
  let paths = 0;
  let ms = 0;
  let finished = 0;
  for (const p of pictures.values()) {
    paths += p.pathsDone;
    ms += p.msTotal;
    if (p.finished) finished++;
  }
  return { pictures: pictures.size, paths, ms, finished, paperMm, powerOns, drawing: drawing ?? "" };
}

// ---------- flow ----------

const TWO_PI = 6.283185307179586;

export function flow(particles: number, steps: number) {
  const r = xorshift(7);
  const K = 12;
  const kx = new Float64Array(K);
  const ky = new Float64Array(K);
  const amp = new Float64Array(K);
  const ph = new Float64Array(K);
  for (let k = 0; k < K; k++) {
    kx[k] = (r() - 0.5) * 0.2;
    ky[k] = (r() - 0.5) * 0.2;
    amp[k] = 20 + r() * 30;
    ph[k] = r() * TWO_PI;
  }
  const xs = new Float64Array(particles);
  const ys = new Float64Array(particles);
  for (let i = 0; i < particles; i++) {
    const a = r() * TWO_PI;
    const rad = 60 + r() * 60;
    xs[i] = 210 + rad * Math.cos(a);
    ys[i] = 148.5 + rad * Math.sin(a);
  }
  // Returns the velocity as a pair, as the Rust twin does (writing captured
  // variables from a closure would make V8 box every double).
  const vel = (x: number, y: number): [number, number] => {
    const dx = x - 210;
    const dy = y - 148.5;
    const r2 = dx * dx + dy * dy;
    const f = r2 < 1e-12 ? 0 : (8000 / (TWO_PI * r2)) * (1 - Math.exp(-r2 / 400));
    let u = -dy * f;
    let v = dx * f;
    for (let k = 0; k < K; k++) {
      const c = Math.cos(kx[k] * x + ky[k] * y + ph[k]);
      u += amp[k] * ky[k] * c;
      v -= amp[k] * kx[k] * c;
    }
    return [u, v];
  };
  const dt = 0.05;
  for (let s = 0; s < steps; s++) {
    for (let i = 0; i < particles; i++) {
      const x = xs[i];
      const y = ys[i];
      const [k1u, k1v] = vel(x, y);
      const [k2u, k2v] = vel(x + 0.5 * dt * k1u, y + 0.5 * dt * k1v);
      const [k3u, k3v] = vel(x + 0.5 * dt * k2u, y + 0.5 * dt * k2v);
      const [k4u, k4v] = vel(x + dt * k3u, y + dt * k3v);
      xs[i] = x + (dt / 6) * (k1u + 2 * k2u + 2 * k3u + k4u);
      ys[i] = y + (dt / 6) * (k1v + 2 * k2v + 2 * k3v + k4v);
    }
  }
  let sumX = 0;
  let sumY = 0;
  for (let i = 0; i < particles; i++) {
    sumX += xs[i];
    sumY += ys[i];
  }
  return { sumX, sumY };
}

// ---------- serve ----------

function status(requests: number) {
  const queue = [];
  for (let i = 0; i < 20; i++) {
    queue.push({ id: `p${String(100 + i).padStart(5, "0")}`, family: "chladni", seed: 1000 + i, minutes: 12 + (i % 7) });
  }
  return {
    mode: "live",
    picture: { id: "p00099", family: "sweeps", progress: 0.42, pathsDone: 123, pathsTotal: 290 },
    queue,
    requests,
  };
}

export function serve(port: number): void {
  // "listening" on stdout tells the driver the service is ready.
  let requests = 0;
  const server = createServer((req, res) => {
    if (req.url === "/api/status") {
      requests++;
      const body = JSON.stringify(status(requests));
      res.writeHead(200, { "content-type": "application/json", "content-length": Buffer.byteLength(body) });
      res.end(body);
    } else {
      res.writeHead(404);
      res.end();
    }
  });
  server.listen(port, "127.0.0.1", () => console.log("listening"));
  process.on("SIGTERM", () => server.close(() => process.exit(0)));
}

// ---------- stream ----------

export async function stream(url: string, file: string, count: number) {
  const raw = readFileSync(file);
  const n = Math.min(count, Math.floor(raw.length / 4));
  const records: BridgeRecord[] = new Array(n);
  for (let i = 0; i < n; i++) {
    const o = i * 4;
    const dt = raw[o] | (raw[o + 1] << 8);
    records[i] = [dt < 50 ? 50 : dt, raw[o + 2], raw[o + 3]];
  }
  const t0 = performance.now();
  const client = await BridgeClient.connect(url, { timeoutMs: 30000 });
  const connectMs = performance.now() - t0;
  const cpu = () => {
    const c = process.cpuUsage();
    return (c.user + c.system) / 1000;
  };
  const c0 = cpu();
  const t1 = performance.now();
  // The second half of the run, once warm: the share a long drawing would take.
  let mid: { t: number; c: number } | null = null;
  const { done } = await client.run(records, {
    onProgress: (p) => {
      if (!mid && p.consumed * 2 >= p.total) mid = { t: performance.now(), c: cpu() };
    },
  });
  const tEnd = performance.now();
  const cEnd = cpu();
  client.close();
  const m = mid ?? { t: t1, c: c0 };
  return {
    result: { records: done.records, status: done.status },
    connectMs,
    playMs: tEnd - t1,
    playCpuMs: cEnd - c0,
    steadyMs: tEnd - m.t,
    steadyCpuMs: cEnd - m.c,
  };
}
