// The engine's worker (PLAN.md §6): the engine in WebAssembly, off the
// page's thread. Long jobs run in steps, so a cancel gets through.

import wasmUrl from "./engine/engine.wasm?url";
import { EngineHost } from "./engine/engine.ts";
import { runJob } from "./engine/jobs.ts";
import type { Reply, Request } from "./engine/protocol.ts";
import { runGolden } from "./golden/golden.ts";

/** The part of a dedicated worker's global scope used here. */
interface WorkerScope {
  onmessage: ((event: MessageEvent<Request>) => void) | null;
  postMessage(message: Reply, transfer?: Transferable[]): void;
}

const scope = self as unknown as WorkerScope;
const host = EngineHost.fromUrl(wasmUrl);
const running = new Map<number, AbortController>();

function post(reply: Reply, transfer: Transferable[] = []): void {
  scope.postMessage(reply, transfer);
}

scope.onmessage = (event) => {
  void handle(event.data);
};

async function handle(request: Request): Promise<void> {
  if (request.type === "cancel") {
    running.get(request.id)?.abort();
    return;
  }
  const { id } = request;
  const controller = new AbortController();
  running.set(id, controller);
  try {
    const h = await host;
    switch (request.type) {
      case "version":
        post({ id, type: "version", value: (await h.engine()).version() });
        break;
      case "golden": {
        const value = await runGolden(h, { signal: controller.signal, onCheck: (check) => post({ id, type: "check", check }) });
        const assets = [location.pathname, new URL(wasmUrl, location.href).pathname];
        post({ id, type: "golden", value: { ...value, assets } });
        break;
      }
      case "job": {
        const value = await runJob(await h.engine(), request.kind, request.params, {
          signal: controller.signal,
          onStep: (s) => post({ id, type: "progress", progress: { done: s.done, total: s.total, n: s.n, ms: s.ms } }),
        });
        post({ id, type: "job", value }, [value.buffer as ArrayBuffer]);
        break;
      }
    }
  } catch (e) {
    if (controller.signal.aborted) post({ id, type: "cancelled" });
    else post({ id, type: "error", message: e instanceof Error ? `${e.name}: ${e.message}` : String(e) });
  } finally {
    running.delete(id);
  }
}
