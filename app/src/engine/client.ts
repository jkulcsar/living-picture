// The page's side of the engine worker (app/src/worker.ts).

import type { Check, GoldenReport } from "../golden/golden.ts";
import type { Versions } from "./engine.ts";
import type { JobProgress, Reply, Request } from "./protocol.ts";

type Body = Request extends infer R ? (R extends { type: "cancel" } ? never : Omit<R, "id">) : never;

interface Pending {
  resolve(value: unknown): void;
  reject(error: unknown): void;
  onCheck?(check: Check): void;
  onProgress?(progress: JobProgress): void;
}

/** A running job: its result, and a way to cancel it. */
export interface RunningJob {
  result: Promise<Uint8Array>;
  cancel(): void;
}

export class EngineClient {
  #worker: Worker;
  #next = 1;
  #pending = new Map<number, Pending>();
  /** Set when the worker failed: it will never answer, so every request fails at once. */
  #failed: Error | undefined;

  constructor() {
    this.#worker = new Worker(new URL("../worker.ts", import.meta.url), { type: "module" });
    this.#worker.onmessage = (event: MessageEvent<Reply>) => this.#receive(event.data);
    this.#worker.onerror = (event) => {
      const error = new Error(event.message || "the engine worker failed to start");
      this.#failed = error;
      for (const p of this.#pending.values()) p.reject(error);
      this.#pending.clear();
    };
  }

  version(): Promise<Versions> {
    return this.#send({ type: "version" }).result as Promise<Versions>;
  }

  /** The golden test, run inside the worker. */
  golden(onCheck?: (check: Check) => void): Promise<GoldenReport> {
    return this.#send({ type: "golden" }, { onCheck }).result as Promise<GoldenReport>;
  }

  /** A resumable job, run in the worker in steps of about 40 ms. */
  job(kind: number, params?: Uint8Array, onProgress?: (p: JobProgress) => void): RunningJob {
    const { id, result } = this.#send({ type: "job", kind, params }, { onProgress });
    return {
      result: result as Promise<Uint8Array>,
      cancel: () => this.#worker.postMessage({ id, type: "cancel" } satisfies Request),
    };
  }

  #send(body: Body, hooks: Pick<Pending, "onCheck" | "onProgress"> = {}): { id: number; result: Promise<unknown> } {
    const id = this.#next++;
    if (this.#failed) return { id, result: Promise.reject(this.#failed) };
    const result = new Promise<unknown>((resolve, reject) => this.#pending.set(id, { resolve, reject, ...hooks }));
    this.#worker.postMessage({ ...body, id } as Request);
    return { id, result };
  }

  #receive(reply: Reply): void {
    const p = this.#pending.get(reply.id);
    if (!p) return;
    switch (reply.type) {
      case "check":
        p.onCheck?.(reply.check);
        return;
      case "progress":
        p.onProgress?.(reply.progress);
        return;
      case "cancelled":
        p.reject(new DOMException("cancelled", "AbortError"));
        break;
      case "error":
        p.reject(new Error(reply.message));
        break;
      default:
        p.resolve(reply.value);
    }
    this.#pending.delete(reply.id);
  }
}
