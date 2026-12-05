// The golden test in WebKit (PLAN.md §3), Safari's engine, on the Mac:
// builds the app into target/app-check, serves it on 127.0.0.1 with the
// isolation headers, opens /#golden in Playwright's WebKit and judges the
// report the page posts as the LAN server does (scripts/app-server.ts).
// Not a substitute for the phone, but the phone's bugs so far showed here
// too: WebKit runs message tasks before timers (app/src/engine/jobs.ts).
// With the yield that failed on the phone, this run fails the same way and
// vitest in V8 stays green.
//
// Then, on the same build, a smoke test of Chladni figures end to end (S1
// item 4) at a phone's size: /#chladni draws the defaults by itself and
// posts its times; the test checks the report (both times numbers, no
// error), that the page raised no error, and the canvas: the sheet at the
// report's pixels per mm, every pixel opaque, ink on part of it, and ink in
// the caption's box, which only the composed picture's ink preview has (the
// raw lines stay inside the picture). Then, on the same page, how it
// behaves: the sheet stays put through a draw and the progress bar never
// goes back; a refused draw leaves no second error once the inputs are
// fixed; a bad seed's error goes by the seed box, not in the parameters'
// label; a long refused value doesn't widen the page.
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
import type { Browser, Page } from "playwright";
import { build } from "vite";
import { SEED_RULE } from "../app/src/draw.ts";
import { A3 } from "../app/src/engine/engine.ts";
import { isolation, judge, REPORT_LIMIT, servedFile, timing, type Golden } from "./app-server.ts";

const root = resolve(fileURLToPath(new URL("..", import.meta.url)));
const dir = join(root, "target/app-check");
const TIMEOUT_MS = 120_000;
/** A phone's screen, as the smoke test draws on it: an iPhone's CSS size at 3 device pixels each. */
const PHONE = { viewport: { width: 390, height: 844 }, deviceScaleFactor: 3, isMobile: true, hasTouch: true };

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

/** A report the page will post, by kind: the engine check's, and the timings. */
function deferred() {
  let resolve: (report: unknown) => void = () => {};
  const promise = new Promise<unknown>((ok) => (resolve = ok));
  return { promise, resolve };
}
const reports = { golden: deferred(), timing: deferred() };

await build({ configFile: join(root, "vite.config.ts"), logLevel: "warn", build: { outDir: dir, emptyOutDir: true } });

const server = createServer((req, res) => {
  if (req.method === "POST" && req.url === "/__lp/report") {
    body(req).then(
      (text) => {
        const report = JSON.parse(text);
        (report?.kind === "timing" ? reports.timing : reports.golden).resolve(report);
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
const base = `http://127.0.0.1:${(server.address() as AddressInfo).port}`;

/**
 * The report a page posts, or a failure: none within the timeout, or the page showed a failure
 * (`failed`) and posted nothing within 5 s of it (one that can't post, say the engine didn't load).
 */
async function reportOf(page: Page, posted: Promise<unknown>, failed: string): Promise<unknown> {
  const failedWithoutReport = page
    .waitForSelector(failed, { timeout: 0 })
    .then(() => new Promise((ok) => setTimeout(ok, 5_000)))
    .then(() => Promise.reject(new Error("the page failed and posted no report")));
  failedWithoutReport.catch(() => {});
  return Promise.race([
    posted,
    failedWithoutReport,
    new Promise((_, fail) => setTimeout(() => fail(new Error(`no report within ${TIMEOUT_MS / 1000} s`)), TIMEOUT_MS)),
  ]);
}

async function showPage(page: Page | undefined): Promise<void> {
  const text = await page?.innerText("main").catch(() => "");
  if (text) console.error(`The page shows:\n${text}`);
}

/** The engine check: the server's verdict on the page's report. */
async function goldenCheck(browser: Browser): Promise<boolean> {
  const url = `${base}/#golden`;
  let page: Page | undefined;
  try {
    page = await browser.newPage();
    page.on("pageerror", (e) => console.log(`page error: ${e.message}`));
    await page.goto(url);
    // A page that failed posts its report just after showing so.
    const report = (await reportOf(page, reports.golden.promise, ".verdict.bad")) as {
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
    return verdict.verdict === "passed";
  } catch (e) {
    console.error(e instanceof Error ? e.message : e);
    await showPage(page);
    return false;
  } finally {
    await page?.close();
  }
}

/** Chladni's defaults drawn at a phone's size: the timing report, the page's errors, the canvas; then how the page behaves (`pageChecks`). */
async function chladniCheck(browser: Browser): Promise<boolean> {
  const url = `${base}/#chladni`;
  const context = await browser.newContext(PHONE);
  const errors: string[] = [];
  let page: Page | undefined;
  try {
    page = await context.newPage();
    page.on("pageerror", (e) => errors.push(e.message));
    await page.goto(url);
    const report = (await reportOf(page, reports.timing.promise, ".chladni[data-state=failed]")) as {
      stages?: Record<string, number>;
      pxPerMm: number;
      budget?: { minutes: number; lifts: number };
    };
    const t = timing(report);
    // Opaque pixels darker than the paper (248, 247, 243), and those in the caption's box. A canvas
    // never painted, or reset, is transparent black; the raw lines draw nothing in the caption's box.
    const box = [A3.caption.x0, A3.caption.y0, A3.caption.x1, A3.caption.y1].map((um) => Math.round((um / 1000) * report.pxPerMm));
    const pixels = await page.evaluate(([x0, y0, x1, y1]) => {
      const canvas = document.querySelector<HTMLCanvasElement>("canvas.sheet")!;
      const data = canvas.getContext("2d")!.getImageData(0, 0, canvas.width, canvas.height).data;
      let dark = 0;
      let notOpaque = 0;
      let caption = 0;
      for (let i = 0; i < data.length; i += 4) {
        if (data[i + 3] !== 255) notOpaque++;
        else if (data[i] < 200) {
          dark++;
          const [x, y] = [(i / 4) % canvas.width, Math.floor(i / 4 / canvas.width)];
          if (x >= x0 && x < x1 && y >= y0 && y < y1) caption++;
        }
      }
      return { dark, notOpaque, caption, all: data.length / 4, width: canvas.width, height: canvas.height };
    }, box);
    const ms = (v: number | null) => (v === null ? "none" : `${v < 10 ? v.toFixed(1) : Math.round(v)} ms`);
    const { width, height } = PHONE.viewport;
    console.log(`\nChladni in WebKit, ${width} × ${height} at ${PHONE.deviceScaleFactor}×, ${url}`);
    console.log(`  first preview ${ms(t.firstPreviewMs)}, full picture ${ms(t.fullPictureMs)}, from the click`);
    const stages = Object.entries(report.stages ?? {}).map(([s, v]) => `${s} ${ms(v)}`);
    if (stages.length) console.log(`  ${stages.join(", ")}`);
    if (report.budget) console.log(`  budget ${report.budget.minutes.toFixed(1)} min, ${report.budget.lifts} lifts`);
    console.log(
      `  canvas ${pixels.width} × ${pixels.height} (${report.pxPerMm} px/mm): ${pixels.dark} of ${pixels.all} pixels darker than the paper, ${pixels.caption} of them in the caption's box, ${pixels.notOpaque} not opaque`,
    );
    const sheet = [(A3.area.x1 / 1000) * report.pxPerMm, (A3.area.y1 / 1000) * report.pxPerMm];
    const canvasProblems = [
      ...(pixels.width === sheet[0] && pixels.height === sheet[1] ? [] : [`the canvas isn't the sheet at ${report.pxPerMm} px/mm`]),
      ...(pixels.notOpaque === 0 ? [] : [`${pixels.notOpaque} pixels aren't opaque: the canvas wasn't painted`]),
      ...(pixels.dark > 1_000 ? [] : ["the canvas is blank"]),
      ...(pixels.dark < pixels.all / 2 ? [] : ["the canvas is mostly ink"]),
      ...(pixels.caption > 0 ? [] : ["no ink in the caption's box: the ink preview didn't draw"]),
    ];
    const behaviour = await pageChecks(page);
    const problems = [
      ...(t.ok ? [] : [`the picture failed: ${t.error}`]),
      ...canvasProblems,
      ...behaviour,
      ...errors.map((e) => `page error: ${e}`),
    ];
    console.log(problems.length ? `FAILED: ${problems.join("; ")}` : "PASSED: drawn, timed and reported");
    return problems.length === 0;
  } catch (e) {
    console.error(e instanceof Error ? e.message : e);
    for (const error of errors) console.error(`page error: ${error}`);
    await showPage(page);
    return false;
  } finally {
    await context.close();
  }
}

/** A record, in the page, of a draw: the layout after each render and each frame, and the progress bar's values. */
interface DrawRecord {
  frames: { state: string | null; top: number; height: number }[];
  bar: number[];
}

/**
 * How the page behaves around a draw, on the page /#chladni drew on: what went wrong, if anything.
 * Each check names the defect it guards against.
 */
async function pageChecks(page: Page): Promise<string[]> {
  const problems: string[] = [];
  const section = page.locator("section.chladni");
  const label = section.locator("p.label");
  const [n, m, levels] = [0, 1, 2].map((i) => section.locator(".fields input").nth(i));
  const seed = section.locator(".seed input");
  const button = (name: string) => section.getByRole("button", { name, exact: true });
  const state = () => section.getAttribute("data-state");
  const labelText = () => label.evaluate((el) => el.textContent ?? "");
  /** Types into a field and waits for the page's check of it, a new label; notes one red, or not, against `bad`. */
  const type = async (field: typeof n, value: string, bad: boolean) => {
    const was = await labelText();
    await field.fill(value);
    await page.waitForFunction((was) => document.querySelector("section.chladni p.label")?.textContent !== was, was);
    const red = (await label.getAttribute("class"))?.split(" ").includes("bad") ?? false;
    if (red !== bad) problems.push(`with ${value} typed, the label "${await labelText()}" is ${red ? "" : "not "}red`);
  };
  /** The status line's failure, if it shows one. */
  const verdict = async () => ((await section.locator(".status .verdict").count()) ? section.locator(".status .verdict").innerText() : "");

  // A long draw (the densest figure): the sheet stays put and the page keeps its height while it runs
  // (the progress line has its space; the last summary stays, dimmed), and the bar never goes back.
  await type(n, "19", false);
  await type(m, "20", false);
  await type(levels, "20", false);
  await page.evaluate(() => {
    const w = window as unknown as { record: DrawRecord };
    const record: DrawRecord = { frames: [], bar: [] };
    w.record = record;
    const sheet = document.querySelector("canvas.sheet")!;
    const section = document.querySelector("section.chladni")!;
    const sample = () =>
      record.frames.push({
        state: section.getAttribute("data-state"),
        top: sheet.getBoundingClientRect().top + scrollY,
        height: document.documentElement.scrollHeight,
      });
    sample();
    // After every render, and every frame.
    new MutationObserver(sample).observe(section, { subtree: true, childList: true, attributes: true, characterData: true });
    const frame = () => {
      sample();
      if (record.frames.length < 10_000) requestAnimationFrame(frame);
    };
    requestAnimationFrame(frame);
    // Every value the page gives the bar.
    const value = Object.getOwnPropertyDescriptor(HTMLProgressElement.prototype, "value")!;
    Object.defineProperty(HTMLProgressElement.prototype, "value", {
      ...value,
      set(v: number) {
        record.bar.push(Number(v));
        value.set!.call(this, v);
      },
    });
  });
  await button("Draw").click();
  await page.waitForFunction(() => {
    const { frames } = (window as unknown as { record: DrawRecord }).record;
    const start = frames.findIndex((f) => f.state === "drawing");
    return start >= 0 && frames.slice(start).some((f) => f.state !== "drawing");
  });
  const record = await page.evaluate(() => (window as unknown as { record: DrawRecord }).record);
  const [before] = record.frames;
  const during = record.frames.filter((f) => f.state === "drawing");
  const moved = record.frames.filter((f) => Math.abs(f.top - before.top) > 0.5);
  const shorter = during.filter((f) => f.height < before.height);
  const back = record.bar.filter((v, i) => i > 0 && v < record.bar[i - 1]);
  console.log(
    `  a draw of 19/20/20: ${during.length} renders and frames while drawing, the sheet at ${before.top.toFixed(1)} px in ${record.frames.length - moved.length} of ${record.frames.length}, the bar given ${record.bar.length} values: ${record.bar.map((v) => v.toFixed(2)).join(" ")}`,
  );
  if ((await state()) !== "drawn") problems.push(`the draw of 19/20/20 ended ${await state()}`);
  if (during.length === 0) problems.push("no render while drawing");
  if (moved.length) problems.push(`the sheet moved during a draw: ${moved.map((f) => `${f.state} ${f.top.toFixed(1)}`).join(", ")}`);
  if (shorter.length) problems.push(`the page got shorter during a draw: ${shorter.map((f) => f.height).join(", ")} < ${before.height}`);
  if (record.bar.length < 4) problems.push(`the progress bar was given ${record.bar.length} values`);
  if (back.length) problems.push(`the progress bar went back: ${record.bar.map((v) => v.toFixed(3)).join(" ")}`);

  // A refused draw: the label says why, once. Fixing the inputs leaves no error behind.
  await type(n, "3", false);
  await type(m, "3", true);
  await button("Draw").click();
  await page.locator("section.chladni[data-state=failed]").waitFor();
  const refusal = await labelText();
  if (!refusal.startsWith("n = m = 3")) problems.push(`a refused draw's label reads "${refusal}"`);
  if (await verdict()) problems.push(`a refused draw's error is said twice: "${await verdict()}"`);
  await type(m, "7", false);
  if (await verdict()) problems.push(`the inputs fixed, an earlier refusal still shows: "${await verdict()}"`);
  await type(m, "21", true);
  if (await verdict()) problems.push(`another refusal shows with the earlier one: "${await verdict()}"`);
  await type(m, "7", false);

  // A bad seed: its error goes by the seed box, and the parameters' label stays theirs.
  const labelBefore = await labelText();
  await seed.fill("");
  await button("Vary").click();
  const seedError = section.locator(".seed-error");
  const shown = await seedError.waitFor({ timeout: 5_000 }).then(
    () => true,
    () => false,
  );
  if (!shown) problems.push("Vary with an empty seed box shows no error by the seed box");
  else if ((await seedError.innerText()) !== SEED_RULE) problems.push(`the seed's error reads "${await seedError.innerText()}"`);
  if ((await labelText()) !== labelBefore || (await label.getAttribute("class"))?.includes("bad")) {
    problems.push(`a bad seed changed the parameters' label to "${await labelText()}"`);
  }
  if ((await seed.getAttribute("aria-invalid")) !== "true") problems.push("the seed box isn't marked invalid");
  await seed.fill("4");
  if (await seedError.count()) problems.push("the seed's error stays once the seed is edited");
  await button("Vary").click();
  await label.filter({ hasText: "from seed 4" }).waitFor();

  // A huge value is refused in a few characters, and the page doesn't scroll sideways; nor with a
  // label of 400 digits, which the label's style wraps.
  const wide = () => page.evaluate(() => document.documentElement.scrollWidth - innerWidth);
  for (const [value, says] of [
    ["1e300", "levels = 1e300: "],
    ["9".repeat(68), "levels = 1e68: "],
  ]) {
    await type(levels, value, true);
    const text = await labelText();
    if (!text.startsWith(says)) problems.push(`levels = ${value.slice(0, 12)}… is refused as "${text}"`);
    if ((await wide()) > 0) problems.push(`levels = ${value.slice(0, 12)}… widens the page by ${await wide()} px`);
  }
  await label.evaluate((el) => {
    const probe = el.cloneNode() as HTMLElement;
    probe.textContent = "9".repeat(400);
    probe.id = "probe";
    el.after(probe);
  });
  if ((await wide()) > 0) problems.push(`a label of 400 digits widens the page by ${await wide()} px`);
  await page.evaluate(() => document.getElementById("probe")?.remove());
  await button("Defaults").click();
  return problems;
}

const { webkit } = await import("playwright");
let browser: Browser;
try {
  browser = await webkit.launch();
} catch (e) {
  console.error(`${e instanceof Error ? e.message.split("\n")[0] : e}\nInstall the browser once: npx playwright install webkit`);
  server.close();
  process.exit(1);
}
let status = 1;
try {
  const golden = await goldenCheck(browser);
  const chladni = await chladniCheck(browser);
  if (golden && chladni) status = 0;
} finally {
  await browser.close();
  server.close();
}
process.exit(status);
