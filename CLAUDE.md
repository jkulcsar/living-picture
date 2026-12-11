# Living Picture: notes for Claude

The software for a pen plotter in a picture frame, driven by a Raspberry Pi 1 B+.

**Read [`PLAN.md`](PLAN.md) first.** It holds the architecture (§2), the engine's
rules (§3), the phases with their gates (§11), the decisions (§13) and the open
questions (§14). Work follows the phases; don't build beyond the current one
without asking. The hardware build plan, whose phases run alongside, is
[`LIVING_PICTURE.md`](LIVING_PICTURE.md) (moved here from retraject on 2026-12-10).

## Commands

```sh
npm test                 # every test: rustfmt, clippy, cargo test, lp golden, vitest (golden in V8), tsc, the build + golden in WebKit, the bridge's Python tests
npm run vitest           # vitest alone (watch mode); builds the WebAssembly engine first
npm run golden:pi        # the golden test on arm32v6-01
npm run golden:webkit    # the golden test and the Chladni smoke test in Playwright's WebKit (Safari's engine), part of npm test
npm run serve            # the app over https://mac.lp.<domain>/ (port 443); /#golden and /#chladni post reports to test-results/
bench/runtime/build.sh   # the runtime benchmark, Mac and Pi 1 builds
```

- The workspace is `crates/` (`engine` is `no_std`; `engine-wasm` is the
  ABI, documented in its `lib.rs`), the app is `app/`. A change that moves
  the golden fingerprint needs a new engine version
  (`crates/engine/README.md`).
- Rust lives in `~/.cargo/bin`, which isn't always on PATH in the tool's shell:
  `export PATH="$HOME/.cargo/bin:$PATH"`.
- For the Pi 1 (ARMv6), cross-compile with
  `cargo zigbuild --release --target arm-unknown-linux-gnueabihf.2.36`.
- The bridge's tests run in a Python virtual environment with `websockets`
  (`pi/bridge/README.md`).

## The shell

- The Bash tool runs zsh, which doesn't split `$VAR` into words: `dig $q`
  with `q="name MX"` queries one name containing a space. Use arrays, pass
  separate arguments, or write a `#!/bin/bash` script.
- `ls`, `cat` and `grep` are aliased (eza, bat, ugrep). Use `command ls`,
  and the like, when the exact output matters.
- Don't edit a bash script while a background run of it is still going.
- A script that runs `cargo test` with a timeout must kill the test program
  too, not only cargo. Python's `subprocess.run(..., timeout=300)` kills cargo
  alone; the test binary cargo started (it shows up as `engine-<16 hex
  digits>`) keeps running. On 2026-12-04 a hand-made mutation check of
  `ink.rs` (one changed line per run, in a scratchpad copy of the workspace)
  hit two mutants that loop forever. The two test binaries were left behind
  and each ran at 100 % of a core for two days, until they were found and
  stopped on 2026-12-06. Start the run in its own process group and kill the
  group:

  ```python
  p = subprocess.Popen(cmd, cwd=root, env=env, start_new_session=True,
                       stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
  try:
      out, err = p.communicate(timeout=300)
  except subprocess.TimeoutExpired:
      os.killpg(p.pid, signal.SIGKILL)  # cargo and the test binary
      out, err = p.communicate()
  ```

  After a run like this, `pgrep -fl 'target/debug'` should find nothing.

## The Pis and the home network

- Hosts: `arm32v6-01` (192.168.10.106, the bench Pi with the bridge) and
  `arm32v6-02` (192.168.10.107); `ssh <host>`. On arm32v6-01, `pigpiod` and
  `retraject-bridge` (port 8765) run as systemd services. `~/lp-bench` holds
  the benchmark's copies.
- Installing packages or system services on a Pi needs the user's OK.
- The 12 V motor supply goes off before a Pi shuts down.
- Never stop processes by a name pattern that can also match
  `/opt/retraject-bridge/bridge.py`; track test processes by pid.
- The WiFi password never appears in chat, logs or git, and the network's
  name stays out of git too.
- The router is a MikroTik RB5009 (`ssh admin@192.168.10.1`), documented in
  the separate `machines` repository. Read-only commands are fine; changes
  need the user's OK.
- `.local` names don't resolve over the Pis' WiFi adapters. Use addresses,
  or the names below.

## HTTPS on the LAN (PLAN.md §6)

- `frame.lp.<domain>` and `mac.lp.<domain>` point to the Pi's and the Mac's
  fixed addresses. The DNS is at Cloudflare. The router holds a static entry
  for the frame, so its name works offline.
- One wildcard certificate, `*.lp.<domain>`, from Let's Encrypt through the
  DNS challenge, obtained with lego on the Mac. It lives in
  `~/.config/lp/lego/` (the staging copy in `lego-staging/`). The Cloudflare
  token is in the login Keychain, service `lp-cloudflare-dns-token`:
  ```sh
  CF_DNS_API_TOKEN="$(security find-generic-password -a "$USER" -s lp-cloudflare-dns-token -w)" \
    lego run --dns cloudflare --dns.propagation.disable-rns -d '*.lp.<domain>' \
      --key-type EC256 --path ~/.config/lp/lego --server https://acme-v02.api.letsencrypt.org/directory
  ```
  `--dns.propagation.disable-rns` avoids waiting on resolvers that still
  cache an earlier challenge.
- Serve with the cross-origin isolation headers (COOP `same-origin`, COEP
  `require-corp`). Threads in WebAssembly need them.

## Working agreements

- Commit only when asked, in logically grouped commits.
- Use Fable (`model: "fable"`) for reviews and cross-checks.
- Keep personal details out of the repository and out of requests to
  outside services. The domain is written `<domain>` in files that go into
  git.
- Research goes to `docs/research/<topic>.md`. Benchmarks go under `bench/`,
  each with a README that states what was measured and what it showed.
- Engine rules (PLAN.md §3): `libm` only for maths, mulberry32 for the
  generators, stored paths as integer micrometres, golden tests on four
  targets (Mac, V8, Safari on the phone, arm32v6-01).
