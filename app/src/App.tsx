// The app's skeleton (PLAN.md §11, S1): one page for now, with Chladni
// figures end to end (S1 item 4) and the engine check. The screens of
// PLAN.md §6 (Now, Studio, Import, Queue, Gallery, Controls, Journal) come
// in later steps.

import { useEffect, useState } from "preact/hooks";
import { Chladni } from "./Chladni.tsx";
import { EngineClient } from "./engine/client.ts";
import { JOB_GOLDEN } from "./engine/engine.ts";
import { goldenSizes, type Check, type GoldenReport } from "./golden/golden.ts";
import { fmt, send, Timings } from "./page.tsx";

const client = new EngineClient();

type State = "idle" | "running" | "passed" | "failed";

/** Cancels a long job from the page, as the studio will: by a message to the worker. */
async function pageCancel(): Promise<Check> {
  const name = "cancel from the page";
  let steps = 0;
  // 750 million units: seconds of work anywhere.
  const job = client.job(JOB_GOLDEN, goldenSizes(50_000_000, 50_000_000), () => steps++);
  let cancelledAt = 0;
  const timer = setTimeout(() => {
    cancelledAt = performance.now();
    job.cancel();
  }, 300);
  try {
    await job.result;
    return { name, ok: false, detail: "the job finished instead" };
  } catch (e) {
    const latency = performance.now() - cancelledAt;
    const aborted = (e as { name?: string })?.name === "AbortError";
    const t0 = performance.now();
    await client.version();
    const next = performance.now() - t0;
    return {
      name,
      ok: aborted && latency < 300,
      ms: latency,
      detail: `${aborted ? "cancelled" : `failed: ${e}`} after ${steps} steps; the worker confirmed ${fmt(latency)} after the message and answered the next request in ${fmt(next)}`,
    };
  } finally {
    clearTimeout(timer);
  }
}

export function App() {
  const [versions, setVersions] = useState("loading the engine…");
  const [checks, setChecks] = useState<Check[]>([]);
  const [state, setState] = useState<State>("idle");
  const [report, setReport] = useState<GoldenReport>();
  const [sent, setSent] = useState("");
  // One at a time, so neither's times include the other's work in the worker.
  const [drawing, setDrawing] = useState(false);

  async function run() {
    setState("running");
    setChecks([]);
    setReport(undefined);
    setSent("");
    const t0 = performance.now();
    try {
      const golden = await client.golden((check) => setChecks((cs) => [...cs, check]));
      const cancel = await pageCancel();
      setChecks((cs) => [...cs, cancel]);
      const ok = golden.ok && cancel.ok;
      setReport(golden);
      setState(ok ? "passed" : "failed");
      setSent(
        await send({
          ok,
          userAgent: navigator.userAgent,
          secureContext: isSecureContext,
          crossOriginIsolated,
          cores: navigator.hardwareConcurrency,
          ms: performance.now() - t0,
          golden,
          pageCancel: cancel,
          // The files this page runs from: the server marks the report stale if it no longer serves them.
          assets: [new URL(import.meta.url).pathname, ...(golden.assets ?? [])],
        }),
      );
    } catch (e) {
      setChecks((cs) => [...cs, { name: "the golden test", ok: false, detail: String(e) }]);
      setState("failed");
    }
  }

  useEffect(() => {
    client.version().then(
      (v) => setVersions(`engine ${v.engine} · ABI ${v.abi}`),
      (e) => setVersions(`The engine didn't load: ${e instanceof Error ? e.message : e}`),
    );
    if (location.hash === "#golden") void run();
  }, []);

  return (
    <main>
      <header>
        <h1>Living Picture</h1>
        <p>{versions}</p>
      </header>
      <Chladni client={client} blocked={state === "running"} onBusy={setDrawing} />
      <section>
        <h2>Engine check</h2>
        <p class="env">
          {isSecureContext ? "secure context" : "not a secure context"} ·{" "}
          {crossOriginIsolated ? "cross-origin isolated" : "not cross-origin isolated"}
        </p>
        <p>
          The golden test: the engine's fingerprint (mulberry32, libm, a test picture through the composer, the
          planner and the ink preview, and the generator families) against golden.json, as a resumable job in one go
          and at two step sizes; then cancelling, and a new instance after a trap.
        </p>
        <button type="button" onClick={run} disabled={state === "running" || drawing}>
          {state === "running" ? "Running…" : "Run the golden test"}
        </button>
        {state === "passed" && <p class="verdict ok">Every check passed.</p>}
        {state === "failed" && <p class="verdict bad">Some checks failed.</p>}
        <ul class="checks">
          {checks.map((c) => (
            <li key={c.name} class={c.ok ? "ok" : "bad"}>
              <span class="mark">{c.ok ? "✓" : "✗"}</span>
              <b>{c.name}</b>
              {c.ms !== undefined && <span class="ms">{fmt(c.ms)}</span>}
              <div class="detail">{c.detail}</div>
            </li>
          ))}
        </ul>
        {report && <Timings ms={report.ms} />}
        {sent && <p class="sent">{sent}</p>}
      </section>
    </main>
  );
}
