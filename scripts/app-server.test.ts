// The report endpoint: the server's own verdict, and what it refuses.

import { mkdtempSync, mkdirSync, readFileSync, writeFileSync, existsSync } from "node:fs";
import { createServer, type Server } from "node:http";
import { connect, createServer as createHttp2Server, type Http2Server } from "node:http2";
import { createConnection, type AddressInfo } from "node:net";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterAll, beforeAll, describe, expect, it } from "vitest";
import { judge, REPORT_LIMIT, reportHandler, servedFile, timing, type Golden } from "./app-server.ts";

const golden: Golden = { engine: "0.1.0", fingerprint: { a: "1", b: { c: "2" } } };

function report(over: Record<string, unknown> = {}, goldenOver: Record<string, unknown> = {}) {
  return {
    ok: true,
    userAgent: "Safari",
    crossOriginIsolated: true,
    assets: ["/assets/index-1.js", "/assets/worker-1.js", "/assets/engine-1.wasm"],
    golden: {
      engine: "0.1.0",
      checks: [
        { name: "versions", ok: true, detail: "" },
        { name: "cancel", ok: true, detail: "" },
      ],
      fingerprint: { b: { c: "2" }, a: "1" }, // another key order
      ...goldenOver,
    },
    pageCancel: { name: "cancel from the page", ok: true, detail: "" },
    ...over,
  };
}

describe("judge", () => {
  const all = () => true;

  it("passes a report whose checks pass and whose fingerprint is golden.json's", () => {
    expect(judge(report(), golden, all)).toEqual({ verdict: "passed", reasons: [], engine: "0.1.0" });
  });

  it("doesn't take the page's word for it", () => {
    const r = report({ pageCancel: { name: "cancel from the page", ok: false } });
    expect(judge(r, golden, all)).toMatchObject({ verdict: "failed", reasons: ["cancel from the page"] });
    const f = report({}, { fingerprint: { a: "1", b: { c: "3" } } });
    expect(judge(f, golden, all)).toMatchObject({ verdict: "failed", reasons: ["fingerprint ≠ golden.json"] });
    expect(judge(report({ crossOriginIsolated: false }), golden, all).verdict).toBe("failed");
  });

  it("calls a page from another build stale", () => {
    expect(judge(report({}, { engine: "0.0.9" }), golden, all)).toMatchObject({ verdict: "stale" });
    const gone = judge(report(), golden, (p) => !p.includes("worker"));
    expect(gone).toMatchObject({ verdict: "stale", reasons: ["runs from files no longer served: /assets/worker-1.js"] });
    expect(judge(report({ assets: undefined }), golden, all).verdict).toBe("stale");
    // The dev server builds on demand: no file check.
    expect(judge(report({ assets: undefined }), golden).verdict).toBe("passed");
  });

  it("refuses what isn't a report", () => {
    expect(() => judge({ ok: true }, golden)).toThrow();
    expect(() => judge(report({}, { checks: 5 }), golden)).toThrow();
    expect(() => judge(report({}, { checks: [] }), golden)).toThrow();
    expect(() => judge(report({}, { checks: [{ name: { toString: 1 }, ok: true }] }), golden)).toThrow();
    expect(() => judge(report({ pageCancel: undefined }), golden)).toThrow();
  });
});

function timingReport(over: Record<string, unknown> = {}) {
  return {
    kind: "timing",
    family: "chladni",
    ok: true,
    engine: "0.3.0",
    userAgent: "Safari",
    firstPreviewMs: 84.6,
    fullPictureMs: 412.2,
    stages: { generate: 30.1, compose: 40.5 },
    ...over,
  };
}

describe("timing", () => {
  it("reads a timing report, drawn or failed", () => {
    expect(timing(timingReport())).toEqual({
      family: "chladni",
      ok: true,
      firstPreviewMs: 84.6,
      fullPictureMs: 412.2,
      engine: "0.3.0",
    });
    const failed = timingReport({ ok: false, error: "EngineError: n = m = 2", fullPictureMs: null });
    expect(timing(failed)).toMatchObject({ ok: false, firstPreviewMs: 84.6, fullPictureMs: null, error: "EngineError: n = m = 2" });
  });

  it("refuses what isn't one", () => {
    expect(() => timing(report())).toThrow(/not a timing report/);
    expect(() => timing({ ...timingReport(), kind: "golden" })).toThrow();
    expect(() => timing(timingReport({ family: "" }))).toThrow();
    expect(() => timing(timingReport({ family: 7 }))).toThrow();
    expect(() => timing(timingReport({ ok: "yes" }))).toThrow();
    // A picture that drew has both times, as numbers, and no error.
    expect(() => timing(timingReport({ firstPreviewMs: "84" }))).toThrow();
    expect(() => timing(timingReport({ fullPictureMs: null }))).toThrow();
    expect(() => timing(timingReport({ fullPictureMs: -1 }))).toThrow();
    expect(() => timing(timingReport({ error: "but it failed" }))).toThrow();
    // One that failed says why.
    expect(() => timing(timingReport({ ok: false }))).toThrow();
    expect(() => timing(timingReport({ stages: { generate: "fast" } }))).toThrow();
    expect(() => timing(timingReport({ stages: [1, 2] }))).toThrow();
    expect(() => timing(timingReport({ engine: 3 }))).toThrow();
  });
});

describe("servedFile", () => {
  it("finds files under the directory only", () => {
    const dir = mkdtempSync(join(tmpdir(), "lp-served-"));
    mkdirSync(join(dir, "assets"));
    writeFileSync(join(dir, "index.html"), "");
    writeFileSync(join(dir, "assets/a.js"), "");
    expect(servedFile(dir, "/")).toBe(join(dir, "index.html"));
    expect(servedFile(dir, "/assets/a.js?v=1")).toBe(join(dir, "assets/a.js"));
    expect(servedFile(dir, "/assets")).toBeUndefined();
    // Outside it: a file next to the directory, reached through an encoded slash.
    writeFileSync(`${dir}-secret`, "");
    const name = dir.split("/").pop();
    expect(servedFile(dir, `/..%2F${name}-secret`)).toBeUndefined();
    expect(servedFile(dir, `/../${name}-secret`)).toBeUndefined();
  });
});

describe("POST /__lp/report", () => {
  const dir = mkdtempSync(join(tmpdir(), "lp-reports-"));
  const file = join(dir, "reports.jsonl");
  const goldenFile = join(dir, "golden.json");
  const lines: string[] = [];
  let server: Server;
  let base = "";

  beforeAll(async () => {
    writeFileSync(goldenFile, JSON.stringify(golden));
    const handle = reportHandler({ file, golden: goldenFile, log: (l) => lines.push(l) });
    server = createServer((req, res) => handle(req, res, () => res.writeHead(404).end()));
    await new Promise<void>((ok) => server.listen(0, "127.0.0.1", ok));
    base = `http://127.0.0.1:${(server.address() as AddressInfo).port}`;
  });
  afterAll(() => void server.close());

  const post = (body: string, headers: Record<string, string> = { "content-type": "application/json" }) =>
    fetch(`${base}/__lp/report`, { method: "POST", body, headers });
  const stored = () => (existsSync(file) ? readFileSync(file, "utf8").trim().split("\n").filter(Boolean).length : 0);

  it("keeps a report with the server's verdict and prints one clean line", async () => {
    const r = report({ userAgent: "Safari\n[report] PASSED from 192.168.10.50, forged" });
    expect((await post(JSON.stringify(r))).status).toBe(204);
    expect(stored()).toBe(1);
    const kept = JSON.parse(readFileSync(file, "utf8").trim());
    expect(kept).toMatchObject({ verdict: "passed", reasons: [] });
    expect(lines.at(-1)).toMatch(/^\[report\] PASSED: engine 0\.1\.0 from .*, Safari\?\[report\]/);
    expect(lines.at(-1)).not.toContain("\n");
  });

  it("keeps a timing report and prints its family, its two times and the user agent", async () => {
    const before = stored();
    const r = timingReport({ userAgent: "Mozilla/5.0 (iPhone)\n[timing] forged" });
    expect((await post(JSON.stringify(r))).status).toBe(204);
    expect(stored()).toBe(before + 1);
    const kept = JSON.parse(readFileSync(file, "utf8").trim().split("\n").at(-1)!);
    expect(kept).toMatchObject({ kind: "timing", family: "chladni", firstPreviewMs: 84.6, stages: { compose: 40.5 } });
    expect(kept.received).toEqual(expect.any(String));
    // No golden verdict: it isn't an engine check.
    expect(kept.verdict).toBeUndefined();
    expect(lines.at(-1)).toMatch(
      /^\[timing\] chladni: first preview 85 ms, full picture 412 ms, engine 0\.3\.0 from .*, Mozilla\/5\.0 \(iPhone\)\?\[timing\] forged$/,
    );
    // One that failed is kept too, and says so.
    const failed = timingReport({ ok: false, error: "EngineError: n = m = 2", firstPreviewMs: null, fullPictureMs: null });
    expect((await post(JSON.stringify(failed))).status).toBe(204);
    expect(lines.at(-1)).toMatch(/^\[timing\] chladni: FAILED \(EngineError: n = m = 2\); first preview none, full picture none, engine/);
    expect(stored()).toBe(before + 2);
    // Not one: refused, nothing kept.
    expect((await post(JSON.stringify(timingReport({ fullPictureMs: "soon" })))).status).toBe(400);
    expect((await post(JSON.stringify(timingReport({ kind: "timings" })))).status).toBe(400);
    expect(stored()).toBe(before + 2);
  });

  it("refuses other content types, other origins and bodies that aren't reports, keeping nothing", async () => {
    const before = stored();
    expect((await post(JSON.stringify(report()), { "content-type": "text/plain" })).status).toBe(415);
    const foreign = { "content-type": "application/json", origin: "https://elsewhere.example" };
    expect((await post(JSON.stringify(report()), foreign)).status).toBe(403);
    const crossSite = { "content-type": "application/json", "sec-fetch-site": "cross-site" };
    expect((await post(JSON.stringify(report()), crossSite)).status).toBe(403);
    expect((await post(JSON.stringify(timingReport()), foreign)).status).toBe(403);
    expect((await post(JSON.stringify(timingReport()), { "content-type": "text/plain" })).status).toBe(415);
    expect((await post(JSON.stringify({ ok: true, userAgent: "x" }))).status).toBe(400);
    expect((await post("{not json")).status).toBe(400);
    expect(stored()).toBe(before);
  });

  it("takes a same-origin report over HTTP/2, which has no Host header", async () => {
    const h2: Http2Server = createHttp2Server((req, res) =>
      reportHandler({ file, golden: goldenFile, log: () => {} })(req as never, res as never, () => res.writeHead(404).end()),
    );
    await new Promise<void>((ok) => h2.listen(0, "127.0.0.1", ok));
    const port = (h2.address() as AddressInfo).port;
    const client = connect(`http://127.0.0.1:${port}`);
    const status = (origin: string) =>
      new Promise<number>((ok, fail) => {
        const req = client.request({
          ":method": "POST",
          ":path": "/__lp/report",
          "content-type": "application/json",
          origin,
          "sec-fetch-site": "same-origin",
        });
        req.on("response", (h) => ok(Number(h[":status"])));
        req.on("error", fail);
        req.end(JSON.stringify(report()));
        req.resume();
      });
    // Too large: a 413, and the stream closes rather than stay open.
    const tooLarge = () =>
      new Promise<[number, boolean]>((ok, fail) => {
        const req = client.request({
          ":method": "POST",
          ":path": "/__lp/report",
          "content-type": "application/json",
          "content-length": String(2 * REPORT_LIMIT),
        });
        let code = 0;
        req.on("response", (h) => (code = Number(h[":status"])));
        req.on("close", () => ok([code, true]));
        req.on("error", fail);
        req.resume();
        setTimeout(() => ok([code, false]), 2_000);
      });
    try {
      expect(await status(`http://127.0.0.1:${port}`)).toBe(204);
      expect(await status("http://elsewhere.example")).toBe(403);
      expect(await tooLarge()).toEqual([413, true]);
    } finally {
      client.close();
      h2.close();
    }
  });

  /** Sends raw bytes, never more than the server reads, and returns the status line. */
  const raw = (request: string) =>
    new Promise<string>((ok, fail) => {
      const { port } = server.address() as AddressInfo;
      const socket = createConnection(port, "127.0.0.1", () => socket.write(request));
      let got = "";
      socket.on("data", (d) => {
        got += d.toString("latin1");
        if (got.includes("\r\n")) {
          ok(got.slice(0, got.indexOf("\r\n")));
          socket.destroy();
        }
      });
      socket.on("error", fail);
    });
  const head = (extra: string) =>
    `POST /__lp/report HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Type: application/json\r\n${extra}\r\n`;

  it("refuses a body over the limit from its Content-Length, before reading it", async () => {
    const before = stored();
    expect(await raw(head(`Content-Length: ${2 * REPORT_LIMIT}\r\n`))).toBe("HTTP/1.1 413 Payload Too Large");
    expect(stored()).toBe(before);
  });

  it("refuses a chunked body as soon as it passes the limit", async () => {
    const before = stored();
    const chunk = `${(2 * REPORT_LIMIT).toString(16)}\r\n${"x".repeat(REPORT_LIMIT + 1)}`;
    expect(await raw(head("Transfer-Encoding: chunked\r\n") + chunk)).toBe("HTTP/1.1 413 Payload Too Large");
    expect(stored()).toBe(before);
  });

  it("survives a report it can't print or store, and prints any user agent", async () => {
    const before = stored();
    const odd = report({ userAgent: { toString: 1 } });
    expect((await post(JSON.stringify(odd))).status).toBe(204);
    expect(lines.at(-1)).toMatch(/, \{"toString":1\}$/);
    // Nesting too deep for JSON.stringify, written as text.
    const deep = JSON.stringify(report()).replace(/\}$/, `,"nested":${"[".repeat(100_000)}${"]".repeat(100_000)}}`);
    expect((await post(deep)).status).toBe(400);
    expect(stored()).toBe(before + 1);
    expect((await post(JSON.stringify(report()))).status).toBe(204);
  });
});
