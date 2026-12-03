import { describe, expect, it } from "vitest";
import { planPath } from "../planner/path";
import { LAWS } from "../trajectory";
import { encodePlannedPath, stepsPerRadian } from "./encode";
import { BridgeClient, compareDone } from "./socket";

/**
 * Against the real Pi bridge — skipped unless BRIDGE_URL is set:
 *
 *   BRIDGE_URL=ws://192.168.10.106:8765 npx vitest run src/hardware/bridge.live.test.ts
 *
 * With the 12 V unplugged nothing turns, but the Pi still plays every
 * wave and counts every step, so DONE checks the whole chain from the
 * planner to the GPIO pins. With the 12 V in, the motors run the tour:
 * keep hands off.
 */
const env = (globalThis as { process?: { env: Record<string, string | undefined> } }).process?.env ?? {};
const url = env.BRIDGE_URL;

describe.skipIf(!url)("the real bridge", () => {
  it("plays a taught three-joint path and reports exactly the planned steps", async () => {
    const limits = { maxVelocity: 1.2, maxAcceleration: 2.4 };
    const path = planPath({
      waypoints: [
        [0, 0, 0],
        [1.1, -0.7, 0.5],
        [-0.6, 0.4, 1.0],
        [0, 0, 0],
      ],
      laws: [LAWS.quintic, LAWS.trapezoidal, LAWS.quintic],
      limits: [limits, limits, limits],
    });
    const client = await BridgeClient.connect(url!);
    try {
      const run = encodePlannedPath(
        path,
        [0, 1, 2].map((joint) => ({ joint, stepsPerUnit: stepsPerRadian(200, 16) })),
        { minDtUs: client.hello.minDtUs },
      );
      const { done, error } = await client.run(run.records);
      expect(error).toBeUndefined();
      const verdict = compareDone(done, run);
      expect(verdict.axes).toEqual(
        run.pulses.map((p, k) => ({ pulses: p, plannedPulses: p, net: run.net[k], plannedNet: run.net[k], match: true })),
      );
      expect(verdict.match).toBe(true);
      expect(done.exact).toBe(true);
      expect(Math.abs(done.elapsedUs - run.durationUs)).toBeLessThan(1000);
    } finally {
      client.close();
    }
  }, 60_000);
});
