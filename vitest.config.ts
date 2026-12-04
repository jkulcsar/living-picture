import { defineConfig } from "vitest/config";

export default defineConfig({
  oxc: { jsx: { runtime: "automatic", importSource: "preact" } },
  test: {
    include: ["src/**/*.test.ts", "app/src/**/*.test.ts", "scripts/**/*.test.ts"],
    // Builds the engine for WebAssembly first: the golden test runs it in V8.
    globalSetup: ["scripts/vitest-setup.ts"],
  },
});
