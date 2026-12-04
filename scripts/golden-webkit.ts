// The golden test in WebKit (PLAN.md §3), Safari's engine, on the Mac:
// builds the app into target/app-check, serves it on 127.0.0.1 with the
// isolation headers, opens /#golden in Playwright's WebKit and judges the
// report the page posts as the LAN server does (scripts/app-server.ts).
// Not a substitute for the phone, but the phone's bugs so far showed here
// too: WebKit runs message tasks before timers (app/src/engine/jobs.ts).
// With the yield that failed on the phone, this run fails the same way and
// vitest in V8 stays green.
//
//   npm run golden:webkit                 # also run by scripts/test.sh
//
// Needs the browser once: npx playwright install webkit (Playwright is
// pinned, so its WebKit version is too: 27.2 with Playwright 1.65.2).

import { createReadStream, readFileSync } from "node:fs";
import { createServer, type IncomingMessage } from "node:http";
import type { AddressInfo } from "node:net";
import { extname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { build } from "vite";
import { isolation, judge, REPORT_LIMIT, servedFile, type Golden } from "./app-server.ts";

const root = resolve(fileURLToPath(new URL("..", import.meta.url)));
const dir = join(root, "target/app-check");
const TIMEOUT_MS = 120_000;

const types: Record<string, string> = {
  ".html": "text/html; charset=utf-8",
  ".js": "text/javascript",
  ".css": "text/css",
  ".wasm": "application/wasm",
  ".json": "application/json",
  ".svg": "image/svg+xml",
};

function body(req: IncomingMessage): Promise<string> {
  return new Promise((ok, fail) => {
    const chunks: Buffer[] = [];
    let size = 0;
    req.on("data", (c: Buffer) => {
      size += c.length;
      if (size <= REPORT_LIMIT) chunks.push(c);
    });
    req.on("end", () => (size <= REPORT_LIMIT ? ok(Buffer.concat(chunks).toString("utf8")) : fail(new Error("report too large"))));
    req.on("error", fail);
  });
}

await build({ configFile: join(root, "vite.config.ts"), logLevel: "warn", build: { outDir: dir, emptyOutDir: true } });

let received: (report: unknown) => void = () => {};
const reported = new Promise<unknown>((ok) => (received = ok));
const server = createServer((req, res) => {
  if (req.method === "POST" && req.url === "/__lp/report") {
    body(req).then(
      (text) => {
        received(JSON.parse(text));
        res.writeHead(204).end();
      },
      () => res.writeHead(413).end(),
    );
    return;
  }
  const file = servedFile(dir, req.url ?? "/");
  if (req.method !== "GET" || !file) return void res.writeHead(404).end();
  res.writeHead(200, { "content-type": types[extname(file)] ?? "application/octet-stream", ...isolation });
  createReadStream(file).pipe(res);
});
await new Promise<void>((ok) => server.listen(0, "127.0.0.1", ok));
const url = `http://127.0.0.1:${(server.address() as AddressInfo).port}/#golden`;

const { webkit } = await import("playwright");
let browser;
try {
  browser = await webkit.launch();
} catch (e) {
  console.error(`${e instanceof Error ? e.message.split("\n")[0] : e}\nInstall the browser once: npx playwright install webkit`);
  server.close();
  process.exit(1);
}
let status = 1;
let page: Awaited<ReturnType<typeof browser.newPage>> | undefined;
try {
  page = await browser.newPage();
  page.on("pageerror", (e) => console.log(`page error: ${e.message}`));
  await page.goto(url);
  // A page that failed posts its report just after showing so; one that
  // can't (the engine didn't load) never posts: give up 5 s after.
  const failedWithoutReport = page
    .waitForSelector(".verdict.bad", { timeout: 0 })
    .then(() => new Promise((ok) => setTimeout(ok, 5_000)))
    .then(() => Promise.reject(new Error("the page failed and posted no report")));
  failedWithoutReport.catch(() => {});
  const report = (await Promise.race([
    reported,
    failedWithoutReport,
    new Promise((_, fail) => setTimeout(() => fail(new Error(`no report within ${TIMEOUT_MS / 1000} s`)), TIMEOUT_MS)),
  ])) as {
    userAgent: string;
    golden: { checks: { name: string; ok: boolean; ms?: number; detail: string }[] };
    pageCancel: { name: string; ok: boolean; ms?: number; detail: string };
  };
  const version = report.userAgent.match(/Version\/([\d.]+)/)?.[1] ?? "?";
  console.log(`WebKit ${version}, ${url}`);
  for (const c of [...report.golden.checks, report.pageCancel]) {
    const ms = c.ms === undefined ? "" : ` (${c.ms < 10 ? c.ms.toFixed(1) : Math.round(c.ms)} ms)`;
    console.log(`  ${c.ok ? "ok  " : "FAIL"} ${c.name}${ms}: ${c.detail}`);
  }
  const golden = JSON.parse(readFileSync(join(root, "crates/engine/golden.json"), "utf8")) as Golden;
  const verdict = judge(report, golden, (p) => servedFile(dir, p) !== undefined);
  console.log(`${verdict.verdict.toUpperCase()}: engine ${verdict.engine}${verdict.reasons.length ? `; ${verdict.reasons.join("; ")}` : ""}`);
  if (verdict.verdict === "passed") status = 0;
} catch (e) {
  console.error(e instanceof Error ? e.message : e);
  const text = await page?.innerText("main").catch(() => "");
  if (text) console.error(`The page shows:\n${text}`);
} finally {
  await browser.close();
  server.close();
}
process.exit(status);
