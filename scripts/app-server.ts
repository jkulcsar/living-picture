// What the app's servers on the Mac share (PLAN.md §6): the isolation
// headers, and the endpoint that keeps the page's reports: the engine
// check's, and the timings of a generator's picture (the S1 gate records
// each family's time to the first preview and to the full picture on the
// phone). Used by vite.config.ts and scripts/golden-webkit.ts.

import { appendFileSync, existsSync, mkdirSync, readFileSync, statSync } from "node:fs";
import type { IncomingMessage, ServerResponse } from "node:http";
import type { Http2ServerRequest } from "node:http2";
import { dirname, resolve, sep } from "node:path";

/** WebAssembly threads need cross-origin isolation, so the app always has it. */
export const isolation = {
  "Cross-Origin-Opener-Policy": "same-origin",
  "Cross-Origin-Embedder-Policy": "require-corp",
  "Cross-Origin-Resource-Policy": "same-origin",
};

/** The largest report taken. */
export const REPORT_LIMIT = 1024 * 1024;

export interface Golden {
  engine: string;
  fingerprint: unknown;
}

export interface Verdict {
  verdict: "passed" | "failed" | "stale";
  /** Why it isn't "passed". */
  reasons: string[];
  /** The engine version the page ran. */
  engine: string;
}

interface CheckLike {
  name: string;
  ok: boolean;
}

/** JSON with sorted keys, so key order doesn't count as a difference. */
function canonical(v: unknown): string {
  if (Array.isArray(v)) return `[${v.map(canonical).join(",")}]`;
  if (v && typeof v === "object") {
    const o = v as Record<string, unknown>;
    return `{${Object.keys(o)
      .sort()
      .map((k) => `${JSON.stringify(k)}:${canonical(o[k])}`)
      .join(",")}}`;
  }
  return JSON.stringify(v) ?? "undefined";
}

const isObject = (v: unknown): v is Record<string, unknown> => typeof v === "object" && v !== null && !Array.isArray(v);
const isCheck = (v: unknown): v is CheckLike => isObject(v) && typeof v.name === "string" && typeof v.ok === "boolean";

/**
 * The server's own verdict on a report: the page's `ok` isn't trusted. A
 * report passes when every check passed, its fingerprint is golden.json's,
 * the page was cross-origin isolated, and it ran from files this server
 * still serves (`isServed`; leave it out when the server builds on demand).
 * Throws for a body that isn't a report.
 */
export function judge(report: unknown, golden: Golden, isServed?: (path: string) => boolean): Verdict {
  if (!isObject(report) || !isObject(report.golden)) throw new Error("not a report");
  const g = report.golden;
  if (typeof g.engine !== "string" || !Array.isArray(g.checks) || g.checks.length === 0 || !g.checks.every(isCheck)) {
    throw new Error("not a report: golden.engine and golden.checks");
  }
  if (!isCheck(report.pageCancel)) throw new Error("not a report: pageCancel");
  const assets = report.assets;
  if (assets !== undefined && !(Array.isArray(assets) && assets.every((a) => typeof a === "string"))) {
    throw new Error("not a report: assets");
  }

  const stale: string[] = [];
  if (g.engine !== golden.engine) stale.push(`engine ${g.engine}, golden.json ${golden.engine}`);
  if (isServed) {
    if (!assets || assets.length === 0) stale.push("no assets named");
    else {
      const gone = (assets as string[]).filter((a) => !isServed(a));
      if (gone.length) stale.push(`runs from files no longer served: ${gone.join(", ")}`);
    }
  }
  const failed: string[] = [...(g.checks as CheckLike[]), report.pageCancel].filter((c) => !c.ok).map((c) => c.name);
  if (canonical(g.fingerprint) !== canonical(golden.fingerprint)) failed.push("fingerprint ≠ golden.json");
  if (report.crossOriginIsolated !== true) failed.push("not cross-origin isolated");
  return {
    verdict: stale.length ? "stale" : failed.length ? "failed" : "passed",
    reasons: [...stale, ...failed],
    engine: g.engine,
  };
}

/** A timing report, as `timing` reads it. */
export interface Timing {
  family: string;
  ok: boolean;
  /** From the click to the raw lines on screen, and to the ink preview on screen; null if it failed first. */
  firstPreviewMs: number | null;
  fullPictureMs: number | null;
  /** Why it failed, if it did. */
  error?: string;
  engine?: string;
}

const isTime = (v: unknown): v is number => typeof v === "number" && Number.isFinite(v) && v >= 0;

/**
 * A generator picture's timings, posted by the page with #chladni (app/src/Chladni.tsx): `kind`
 * "timing", the family, whether it drew, the two times (numbers, unless it failed), each stage's
 * time, and why it failed. Throws for a body that isn't one.
 */
export function timing(report: unknown): Timing {
  if (!isObject(report) || report.kind !== "timing") throw new Error("not a timing report");
  const { family, ok, firstPreviewMs, fullPictureMs, error, stages, engine } = report;
  if (typeof family !== "string" || family.length === 0 || typeof ok !== "boolean") {
    throw new Error("not a timing report: family and ok");
  }
  if (stages !== undefined && !(isObject(stages) && Object.values(stages).every(isTime))) {
    throw new Error("not a timing report: stages");
  }
  if (engine !== undefined && typeof engine !== "string") throw new Error("not a timing report: engine");
  if (ok) {
    if (!isTime(firstPreviewMs) || !isTime(fullPictureMs) || error !== undefined) {
      throw new Error("not a timing report: a picture that drew has both times and no error");
    }
    return { family, ok, firstPreviewMs, fullPictureMs, engine };
  }
  if (typeof error !== "string") throw new Error("not a timing report: a picture that failed says why");
  const time = (v: unknown) => (isTime(v) ? v : null);
  return { family, ok, firstPreviewMs: time(firstPreviewMs), fullPictureMs: time(fullPictureMs), error, engine };
}

/** A timing report's line: the family, the two times (or why it failed) and the user agent. */
export function timingLine(t: Timing, peer: string | undefined, userAgent: unknown): string {
  const ms = (v: number | null) => (v === null ? "none" : `${Math.round(v)} ms`);
  const times = `first preview ${ms(t.firstPreviewMs)}, full picture ${ms(t.fullPictureMs)}`;
  const outcome = t.ok ? times : `FAILED (${printable(t.error, 300)}); ${times}`;
  const engine = t.engine === undefined ? "" : `, engine ${printable(t.engine, 20)}`;
  return `[timing] ${printable(t.family, 40)}: ${outcome}${engine} from ${peer}, ${printable(userAgent)}`;
}

/** A path the page asked for, as a file under `dir`, if it is one. */
export function servedFile(dir: string, path: string): string | undefined {
  let p: string;
  try {
    p = decodeURIComponent(new URL(path, "http://x").pathname);
  } catch {
    return undefined;
  }
  const file = resolve(dir, `.${p === "/" ? "/index.html" : p}`);
  return file.startsWith(dir + sep) && existsSync(file) && statSync(file).isFile() ? file : undefined;
}

/** Printable, whatever it is: no control characters (a forged second line), not too long. */
const printable = (v: unknown, max = 160) =>
  (typeof v === "string" ? v : (JSON.stringify(v) ?? String(v))).replace(/[\u0000-\u001f\u007f-\u009f]/g, "?").slice(0, max);

export interface ReportOptions {
  /** Where reports are appended, one JSON line each. */
  file: string;
  /** crates/engine/golden.json, read at each report. */
  golden: string;
  /** The directory being served, for the stale check; undefined for the dev server. */
  served?(): string | undefined;
  log?(line: string): void;
}

type Handler = (req: IncomingMessage, res: ServerResponse, next: () => void) => void;

/**
 * POST /__lp/report: judges the engine check's report, keeps it and prints a
 * one-line verdict; or, for a timing report (`kind` "timing"), checks it,
 * keeps it and prints one line with the family, the two times and the user
 * agent. Same origin only: the Origin and Sec-Fetch-Site checks refuse
 * other pages (Vite answers the CORS preflight of a page on localhost, so
 * JSON-only doesn't keep such a page out by itself). JSON only, at most
 * REPORT_LIMIT bytes.
 */
export function reportHandler(options: ReportOptions): Handler {
  const log = options.log ?? ((line: string) => console.log(line));
  return (req, res, next) => {
    if (req.url !== "/__lp/report" || req.method !== "POST") return next();
    const answer = (status: number) => {
      res.statusCode = status;
      res.end();
    };
    if (!/^application\/json\b/i.test(req.headers["content-type"] ?? "")) return answer(415);
    const site = req.headers["sec-fetch-site"];
    if (site !== undefined && site !== "same-origin") return answer(403);
    const origin = req.headers.origin;
    if (origin !== undefined) {
      let host = "";
      try {
        host = new URL(origin).host;
      } catch {}
      // HTTP/2 (Vite's HTTPS) has no Host header, only :authority.
      if (host !== (req.headers.host ?? req.headers[":authority"])) return answer(403);
    }
    const tooLarge = () => {
      // Answer, then drop the connection (HTTP/1.1) or the stream (HTTP/2) rather than read the rest.
      if (req.httpVersionMajor === 1) {
        res.setHeader("Connection", "close");
        res.on("finish", () => req.destroy());
      } else {
        const stream = (req as unknown as Http2ServerRequest).stream;
        stream.on("finish", () => stream.close());
      }
      answer(413);
    };
    if (Number(req.headers["content-length"]) > REPORT_LIMIT) return tooLarge();

    const chunks: Buffer[] = [];
    let size = 0;
    req.on("data", (chunk: Buffer) => {
      if (size > REPORT_LIMIT) return;
      size += chunk.length;
      if (size > REPORT_LIMIT) tooLarge();
      else chunks.push(chunk);
    });
    req.on("end", () => {
      if (size > REPORT_LIMIT) return;
      // Everything that can throw (a strange body, nesting too deep to
      // serialise) happens before anything is stored: a 400, and the server stays up.
      let line: string;
      let stored: string;
      try {
        const report = JSON.parse(Buffer.concat(chunks).toString("utf8")) as Record<string, unknown>;
        const peer = req.socket.remoteAddress;
        if (isObject(report) && report.kind === "timing") {
          const t = timing(report);
          stored = JSON.stringify({ ...report, received: new Date().toISOString(), peer }) + "\n";
          line = timingLine(t, peer, report.userAgent);
        } else {
          const golden = JSON.parse(readFileSync(options.golden, "utf8")) as Golden;
          const dir = options.served?.();
          const verdict = judge(report, golden, dir ? (p) => servedFile(dir, p) !== undefined : undefined);
          const record = { ...report, received: new Date().toISOString(), peer, verdict: verdict.verdict, reasons: verdict.reasons };
          stored = JSON.stringify(record) + "\n";
          const why = verdict.reasons.length ? ` (${printable(verdict.reasons.join("; "), 300)})` : "";
          line = `[report] ${verdict.verdict.toUpperCase()}${why}: engine ${printable(verdict.engine, 20)} from ${peer}, ${printable(report.userAgent)}`;
        }
      } catch {
        return answer(400);
      }
      mkdirSync(dirname(options.file), { recursive: true });
      appendFileSync(options.file, stored);
      log(line);
      answer(204);
    });
  };
}
