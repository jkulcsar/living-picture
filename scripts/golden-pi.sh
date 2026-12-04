#!/bin/bash
# The golden test on a Pi 1 (PLAN.md §3): cross-compiles `lp` and the
# engine's tests for ARMv6, copies them to ~/lp/ on the Pi, and runs them
# there at low priority. Installs nothing.
#
#   scripts/golden-pi.sh [host]      # default arm32v6-01
#
# The report is saved as test-results/golden-<host>.json.
set -euo pipefail
host="${1:-arm32v6-01}"
target=arm-unknown-linux-gnueabihf
cd "$(dirname "$0")/.."
export PATH="$HOME/.cargo/bin:$PATH"

echo "== building for $target"
cargo zigbuild --release -q -p lp --target "$target.2.36"
# The engine's test binary: cargo names it with a hash, so ask cargo for it.
tests=$(cargo zigbuild --release -q -p engine --lib --tests --target "$target.2.36" --message-format=json-render-diagnostics |
  node -e '
    let exe = "";
    for (const line of require("fs").readFileSync(0, "utf8").split("\n")) {
      if (!line.startsWith("{")) continue;
      const m = JSON.parse(line);
      if (m.reason === "compiler-artifact" && m.profile?.test && m.target?.name === "engine" && m.executable) exe = m.executable;
    }
    if (!exe) { console.error("no engine test binary"); process.exit(1); }
    console.log(exe);
  ')

echo "== copying to $host:lp/"
ssh "$host" 'mkdir -p lp'
scp -q "target/$target/release/lp" "$host:lp/lp"
scp -q "$tests" "$host:lp/engine-tests"

echo "== the engine's tests on $host"
ssh "$host" 'cd lp && nice -n 10 ./engine-tests --test-threads 1 -q'

echo "== the golden test on $host"
mkdir -p test-results
status=0
# Once, as JSON, and the summary printed from the kept report, so the
# figures quoted from it are the ones on record.
ssh "$host" 'nice -n 10 lp/lp golden --json' > "test-results/golden-$host.json" || status=$?
node -e '
  const r = JSON.parse(require("fs").readFileSync(process.argv[1], "utf8"));
  console.log(`golden test: engine ${r.engine}, ${r.target}, ${r.build} build`);
  for (const [part, ms] of Object.entries(r.ms)) {
    const ns = r.libm_ns_per_call?.[part];
    console.log(`  ${part.padEnd(16)} ${ms.toFixed(1).padStart(8)} ms${ns === undefined ? "" : `   libm alone ${Math.round(ns)} ns a call`}`);
  }
  for (const d of r.differences) console.log(`  ${d}`);
  console.log(r.ok ? "all agree with golden.json" : "FAILED");
' "test-results/golden-$host.json" || status=$?
echo "report: test-results/golden-$host.json"
exit "$status"
