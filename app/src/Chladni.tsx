// Chladni figures from parameters to the screen (S1 item 4, before the
// Studio of item 5): the engine's parameters for the family, "Vary" and
// "Defaults", and "Draw": the raw lines at once, then the ink preview with
// the caption in their place, with the budget and the times. With #chladni
// in the URL the page draws the defaults by itself and posts the times to
// the server (the S1 gate records each family's on the phone).

import { useEffect, useRef, useState } from "preact/hooks";
import { drawPicture, drawProgress, inkPxPerMm, localDate, readSeed, SEED_RULE, type DrawResult, type Stage } from "./draw.ts";
import type { EngineClient } from "./engine/client.ts";
import { A3, type GeneratorInfo, type GeneratorSource, type InkPreview } from "./engine/engine.ts";
import type { Path } from "./engine/paths.ts";
import { fmt, send, Timings } from "./page.tsx";

const FAMILY = "chladni";
/** The A3 sheet, in mm: the canvas shows all of it, as the ink preview does. */
const SHEET_W = (A3.area.x1 - A3.area.x0) / 1000;
const SHEET_H = (A3.area.y1 - A3.area.y0) / 1000;
/** The A3 profile's paper (crates/engine/src/profile.rs), for the sheet before the ink preview. */
const PAPER = "rgb(248, 247, 243)";
/** The raw lines: the 0.3 mm fineliner's width, a draft's colour. */
const RAW_LINE_UM = 300;
const RAW_COLOUR = "#3b4250";

const STAGE_TEXT: Record<Stage, string> = {
  parameters: "Checking the parameters",
  generate: "Generating the lines",
  "draw lines": "Drawing the lines",
  caption: "Setting the caption",
  compose: "Composing",
  budget: "Planning the budget",
  "ink preview": "Making the ink preview",
  "draw ink": "Drawing the ink",
};

interface Progress {
  stage: Stage;
  /** The job's part and how far it is, for the two jobs. */
  part?: string;
  fraction?: number;
}

/** What a draw left: its result, or its error, and the first preview's time if it got that far. */
interface Outcome {
  result?: DrawResult;
  error?: string;
  /** The error is the engine's refusal of the parameters, which the label shows. */
  refused?: boolean;
  firstPreviewMs?: number;
  pxPerMm: number;
}

/** An error for the page: a refusal is the engine's answer to the parameters, said as it is; anything else names its kind. */
const message = (e: unknown) => {
  const text = e instanceof Error ? `${e.name === "Error" ? "" : `${e.name}: `}${e.message}` : String(e);
  return text.replace(/^EngineError: /, "");
};
const isAbort = (e: unknown) => (e as { name?: string })?.name === "AbortError";

/** The sheet's backing store, sized for `pxPerMm`, cleared to paper. */
function clearSheet(canvas: HTMLCanvasElement, pxPerMm: number): CanvasRenderingContext2D {
  const [w, h] = [SHEET_W * pxPerMm, SHEET_H * pxPerMm];
  if (canvas.width !== w || canvas.height !== h) [canvas.width, canvas.height] = [w, h];
  const ctx = canvas.getContext("2d")!;
  ctx.setTransform(1, 0, 0, 1, 0, 0);
  ctx.fillStyle = PAPER;
  ctx.fillRect(0, 0, w, h);
  return ctx;
}

/** The raw lines, at once, on a clean sheet. */
function drawRaw(canvas: HTMLCanvasElement, paths: Path[], pxPerMm: number): void {
  const ctx = clearSheet(canvas, pxPerMm);
  const scale = pxPerMm / 1000;
  ctx.setTransform(scale, 0, 0, scale, 0, 0);
  ctx.lineWidth = RAW_LINE_UM;
  ctx.lineCap = "round";
  ctx.lineJoin = "round";
  ctx.strokeStyle = RAW_COLOUR;
  ctx.beginPath();
  for (const { points } of paths) {
    ctx.moveTo(points[0], points[1]);
    for (let k = 2; k < points.length; k += 2) ctx.lineTo(points[k], points[k + 1]);
  }
  ctx.stroke();
  ctx.setTransform(1, 0, 0, 1, 0, 0);
}

/** The ink preview in the raw lines' place. */
function drawInk(canvas: HTMLCanvasElement, ink: InkPreview): void {
  if (canvas.width !== ink.width || canvas.height !== ink.height) [canvas.width, canvas.height] = [ink.width, ink.height];
  const ctx = canvas.getContext("2d")!;
  ctx.setTransform(1, 0, 0, 1, 0, 0);
  ctx.putImageData(new ImageData(ink.rgba as Uint8ClampedArray<ArrayBuffer>, ink.width, ink.height), 0, 0);
}

const pxPerMmNow = (canvas: HTMLCanvasElement) => inkPxPerMm(canvas.clientWidth, devicePixelRatio || 1);

export function Chladni({ client, blocked, onBusy }: { client: EngineClient; blocked: boolean; onBusy(busy: boolean): void }) {
  const canvas = useRef<HTMLCanvasElement>(null);
  const [family, setFamily] = useState<GeneratorInfo>();
  const [inputs, setInputs] = useState<Record<string, string>>({});
  const [seed, setSeed] = useState("1");
  /** The seed the inputs came from, while they are unchanged since. */
  const [fromSeed, setFromSeed] = useState<number | null>(null);
  /** The inputs' label, or why the engine refuses them. */
  const [check, setCheck] = useState<{ label?: string; error?: string }>({});
  const checking = useRef(0);
  /** Why Vary can't use the seed box. */
  const [seedError, setSeedError] = useState<string>();
  const [drawing, setDrawing] = useState<AbortController>();
  const [progress, setProgress] = useState<Progress>();
  /** The last draw's, kept while the next one runs. */
  const [outcome, setOutcome] = useState<Outcome>();
  const [sent, setSent] = useState("");

  const show = (info: GeneratorInfo) => {
    setInputs(Object.fromEntries(info.params.map((p) => [p.name, String(info.values[p.name])])));
    setFromSeed(info.seed);
    setCheck({ label: info.label });
  };

  const values = (info: GeneratorInfo, ins = inputs) =>
    info.params.map((p) => (ins[p.name]?.trim() === "" ? NaN : Number(ins[p.name])));
  const source = (info: GeneratorInfo): GeneratorSource =>
    fromSeed !== null ? { from: "seed", seed: fromSeed } : { from: "values", values: values(info) };

  useEffect(() => {
    if (canvas.current) clearSheet(canvas.current, pxPerMmNow(canvas.current));
    client.generator(FAMILY, { from: "defaults" }).then(
      (info) => {
        setFamily(info);
        show(info);
        if (location.hash === "#chladni") void draw(info, { from: "defaults" }, true);
      },
      (e) => setOutcome({ error: `The engine didn't describe the family: ${message(e)}`, pxPerMm: 0 }),
    );
  }, []);

  /** Asks the engine about the inputs as they change: the label, or why not. */
  function edit(name: string, value: string) {
    if (!family) return;
    const next = { ...inputs, [name]: value };
    setInputs(next);
    setFromSeed(null);
    const asked = ++checking.current;
    client.generator(FAMILY, { from: "values", values: values(family, next) }).then(
      (info) => asked === checking.current && setCheck({ label: info.label }),
      (e) => asked === checking.current && setCheck({ error: message(e) }),
    );
  }

  async function vary() {
    // The seed's error goes by the seed box: the label stays the parameters'.
    let s = readSeed(seed);
    if (s === undefined) return setSeedError(SEED_RULE);
    // Again on the seed the inputs already came from: the next seed, so taps go through the seeds.
    if (fromSeed !== null && s === fromSeed) s = (s + 1) % 2 ** 32;
    try {
      const info = await client.generator(FAMILY, { from: "seed", seed: s });
      checking.current++;
      setSeed(String(s));
      setSeedError(undefined);
      show(info);
    } catch (e) {
      setSeedError(message(e));
    }
  }

  function defaults() {
    if (!family) return;
    checking.current++;
    show(family);
  }

  async function draw(info: GeneratorInfo, src: GeneratorSource, report = false) {
    const t0 = performance.now();
    const el = canvas.current!;
    const pxPerMm = pxPerMmNow(el);
    const controller = new AbortController();
    // The last outcome stays, its summary dimmed, until this one's replaces it: the page keeps its
    // height, and the sheet its place.
    setDrawing(controller);
    onBusy(true);
    /** The stage the draw has reached. */
    let reached: Stage = "parameters";
    let firstPreviewMs: number | undefined;
    let done: Outcome;
    try {
      const result = await drawPicture(client, {
        family: FAMILY,
        source: src,
        // The day the picture is made: whether a caption shows the day made or the day it is
        // drawn is PLAN.md §14, question 3; the day made until that is answered.
        date: localDate(),
        pxPerMm,
        t0,
        signal: controller.signal,
        onStage: (stage) => {
          reached = stage;
          setProgress({ stage });
        },
        onProgress: (stage, p) => setProgress({ stage, part: p.name, fraction: p.total ? p.done / p.total : 0 }),
        onRaw: (paths) => {
          drawRaw(el, paths, pxPerMm);
          firstPreviewMs = performance.now() - t0;
        },
        onInk: (ink) => drawInk(el, ink),
      });
      done = { result, pxPerMm, firstPreviewMs: result.ms.firstPreview };
    } catch (e) {
      const error = isAbort(e) ? "Cancelled." : message(e);
      // Refused before any job: the parameters, which the label answers for.
      const refused = !isAbort(e) && reached === "parameters";
      if (refused) setCheck({ error });
      done = { error, refused, firstPreviewMs, pxPerMm };
    } finally {
      setDrawing(undefined);
      setProgress(undefined);
      onBusy(false);
    }
    setOutcome(done);
    setSent("");
    if (report) setSent(await send(await timingReport(info, done, el)));
  }

  async function timingReport(info: GeneratorInfo, o: Outcome, el: HTMLCanvasElement): Promise<object> {
    const engine = await client.version().then(
      (v) => v.engine,
      () => undefined,
    );
    const r = o.result;
    return {
      kind: "timing",
      family: FAMILY,
      ok: r !== undefined,
      ...(r ? {} : { error: o.error ?? "no result" }),
      firstPreviewMs: o.firstPreviewMs ?? null,
      fullPictureMs: r?.ms.fullPicture ?? null,
      stages: r?.ms.stages,
      params: r?.info.values ?? info.values,
      seed: r?.info.seed ?? null,
      caption: r?.caption,
      raw: r?.raw,
      composed: r?.composed,
      budget: r && { minutes: r.budget.minutes, draw_mm: r.budget.draw_mm, lifts: r.budget.lifts, fullest_cell: r.budget.fullest_cell },
      pxPerMm: o.pxPerMm,
      canvas: { cssWidth: el.clientWidth, devicePixelRatio },
      engine,
      userAgent: navigator.userAgent,
      secureContext: isSecureContext,
      crossOriginIsolated,
      cores: navigator.hardwareConcurrency,
      assets: [new URL(import.meta.url).pathname],
    };
  }

  const onDraw = () => {
    if (drawing) return drawing.abort();
    if (family) void draw(family, source(family));
  };

  const r = outcome?.result;
  // A refusal of the parameters is the label's to show; anything else (a cancel, a job that failed) is
  // said by the status line until the next draw.
  const failure = !drawing && !outcome?.refused ? outcome?.error : undefined;
  const disabled = !family || (blocked && !drawing);
  return (
    <section
      class="chladni"
      data-state={drawing ? "drawing" : r ? "drawn" : outcome?.error ? "failed" : "idle"}
      aria-busy={!!drawing}
    >
      <h2>Chladni figures</h2>
      <p>
        A square plate's standing wave and its contour lines (PLAN.md §4.1). The engine draws them in its worker, then
        composes them with the caption, plans the budget and previews the ink.
      </p>
      <form
        class="params"
        onSubmit={(e) => {
          e.preventDefault();
          onDraw();
        }}
      >
        <div class="fields">
          {family?.params.map((p) => (
            <label key={p.name}>
              <span>{p.name}</span>
              <input
                type="number"
                inputMode="numeric"
                min={p.min}
                max={p.max}
                step={p.whole ? 1 : "any"}
                value={inputs[p.name] ?? ""}
                disabled={!!drawing}
                onInput={(e) => edit(p.name, e.currentTarget.value)}
              />
              <small>
                {p.min}–{p.max}
              </small>
            </label>
          ))}
        </div>
        <div class="row">
          <label class="seed">
            <span>seed</span>
            <input
              type="number"
              inputMode="numeric"
              min={0}
              max={2 ** 32 - 1}
              step={1}
              value={seed}
              disabled={!!drawing}
              aria-invalid={!!seedError}
              aria-describedby={seedError ? "seed-error" : undefined}
              onInput={(e) => {
                setSeed(e.currentTarget.value);
                setSeedError(undefined);
              }}
            />
          </label>
          <button type="button" onClick={vary} disabled={!family || !!drawing}>
            Vary
          </button>
          <button type="button" onClick={defaults} disabled={!family || !!drawing}>
            Defaults
          </button>
          <button type="submit" class="primary" disabled={disabled}>
            {drawing ? "Cancel" : "Draw"}
          </button>
        </div>
        {seedError && (
          <p id="seed-error" class="seed-error">
            {seedError}
          </p>
        )}
        <p class={check.error ? "label bad" : "label"}>
          {check.error ?? check.label ?? " "}
          {!check.error && fromSeed !== null && <span class="muted"> · from seed {fromSeed}</span>}
        </p>
      </form>
      {/* One line, its space kept while empty so the sheet below stays put: the draw's progress, or why
          the last draw failed. */}
      <div class="status" role="status">
        {progress ? (
          <>
            <span class="stage">
              {STAGE_TEXT[progress.stage]}
              {progress.part && progress.part !== "done" ? `: ${progress.part}` : ""}…
            </span>
            <progress value={drawProgress(progress.stage, progress.fraction)} max={1} />
          </>
        ) : (
          failure && <span class="verdict bad">{failure}</span>
        )}
      </div>
      <canvas ref={canvas} class="sheet" width={SHEET_W} height={SHEET_H} aria-label="The picture on its A3 sheet" />
      {r && <Summary r={r} stale={!!drawing} />}
      {sent && <p class="sent">{sent}</p>}
    </section>
  );
}

/** A draw's caption, budget and times; `stale` while the next draw runs. */
function Summary({ r, stale }: { r: DrawResult; stale: boolean }) {
  const n = (v: number) => v.toLocaleString("en-GB");
  return (
    <div class={stale ? "summary stale" : "summary"}>
      {/* Non-breaking hyphens: the date stays on one line. */}
      <p class="caption-text">{r.caption.replaceAll("-", "\u2011")}</p>
      <dl>
        <dt>Budget</dt>
        <dd>
          {r.budget.minutes.toFixed(1)} min · {(r.budget.draw_mm / 1000).toFixed(1)} m of line · {n(r.budget.lifts)} lifts
        </dd>
        <dt>Paths</dt>
        <dd>
          {n(r.composed.paths)} paths, {n(r.composed.points)} points (raw: {n(r.raw.paths)}, {n(r.raw.points)})
        </dd>
        <dt>Fullest cell</dt>
        <dd>
          {(100 * r.budget.fullest_cell).toFixed(1)} % of its cap{r.budget.cells_over ? `, ${r.budget.cells_over} over` : ""}
        </dd>
        <dt>Ink preview</dt>
        <dd>
          {r.pxPerMm} px/mm, {n(SHEET_W * r.pxPerMm)} × {n(SHEET_H * r.pxPerMm)} pixels
        </dd>
        <dt>Times</dt>
        <dd>
          first preview <b>{fmt(r.ms.firstPreview)}</b> · full picture <b>{fmt(r.ms.fullPicture)}</b>, from the click
        </dd>
      </dl>
      <Timings ms={r.ms.stages} caption="Time per stage" />
    </div>
  );
}
