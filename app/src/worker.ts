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
        const engine = await h.engine();
        const value = await runJob(engine, request.kind, request.params, {
          signal: controller.signal,
          onStep: (s) => {
            const name = engine.jobPartName(request.kind, s.part);
            post({ id, type: "progress", progress: { done: s.done, total: s.total, part: s.part, name, n: s.n, ms: s.ms } });
          },
        });
        post({ id, type: "job", value }, [value.buffer as ArrayBuffer]);
        break;
      }
      case "generator":
        post({ id, type: "generator", value: (await h.engine()).generator(request.family, request.source) });
        break;
      case "caption": {
        const value = (await h.engine()).caption(request.text);
        post({ id, type: "caption", value }, [value.buffer as ArrayBuffer]);
        break;
      }
      case "budget":
        post({ id, type: "budget", value: (await h.engine()).budget(request.paths) });
        break;
      case "ink": {
        const ink = (await h.engine()).ink(request.paths, request.pxPerMm);
        // Its own buffer, from byte 0: ImageData takes it as it is, and nothing else is transferred with it.
        const rgba = ink.rgba.byteOffset === 0 && ink.rgba.byteLength === ink.rgba.buffer.byteLength ? ink.rgba : ink.rgba.slice();
        post({ id, type: "ink", value: { ...ink, rgba } }, [rgba.buffer as ArrayBuffer]);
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
