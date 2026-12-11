// The app's build and its servers on the Mac (PLAN.md §6).
//
// With the owner's LAN certificate (PLAN.md §6; lego keeps it in ~/.config/lp/lego), the
// dev server and the preview serve https://mac.lp.<domain>/ on port 443, as
// the frame will serve the app; without it, http on port 5173. LP_PORT
// overrides the port. Both send the cross-origin isolation headers, and
// both keep the reports the engine check posts (test-results/reports.jsonl).

import { existsSync, readFileSync, readdirSync } from "node:fs";
import { homedir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { defineConfig, type Plugin, type UserConfig } from "vite";
import { isolation, reportHandler } from "./scripts/app-server.ts";

const here = dirname(fileURLToPath(import.meta.url));

/** The wildcard certificate *.lp.<domain>. The domain comes from its file name, so it never enters the repository. */
function lanCertificate() {
  const dir = join(homedir(), ".config/lp/lego/certificates");
  if (!existsSync(dir)) return undefined;
  const crt = readdirSync(dir).find((f) => /^_\.lp\..+\.crt$/.test(f) && !f.endsWith(".issuer.crt"));
  if (!crt) return undefined;
  const domain = crt.slice("_.lp.".length, -".crt".length);
  return {
    host: `mac.lp.${domain}`,
    cert: readFileSync(join(dir, crt)),
    key: readFileSync(join(dir, crt.replace(/\.crt$/, ".key"))),
  };
}

/** POST /__lp/report (scripts/app-server.ts). The preview also marks a report from files it no longer serves as stale. */
function reports(): Plugin {
  let outDir: string | undefined;
  const options = { file: join(here, "test-results/reports.jsonl"), golden: join(here, "crates/engine/golden.json") };
  return {
    name: "lp-reports",
    configResolved: (config) => void (outDir = resolve(config.root, config.build.outDir)),
    configureServer: (server) => void server.middlewares.use(reportHandler(options)),
    configurePreviewServer: (server) => void server.middlewares.use(reportHandler({ ...options, served: () => outDir })),
  };
}

export default defineConfig((): UserConfig => {
  const lan = lanCertificate();
  const port = Number(process.env.LP_PORT) || (lan ? 443 : 5173);
  const server = {
    host: true, // the phone reaches it over the LAN
    port,
    strictPort: true,
    headers: isolation,
    https: lan ? { cert: lan.cert, key: lan.key } : undefined,
    allowedHosts: lan ? [lan.host] : [],
  };
  return {
    root: join(here, "app"),
    publicDir: false,
    build: { outDir: join(here, "dist/app"), emptyOutDir: true },
    server: { ...server, fs: { allow: [here] } },
    preview: server,
    oxc: { jsx: { runtime: "automatic", importSource: "preact" } },
    worker: { format: "es" },
    plugins: [reports()],
  };
});
