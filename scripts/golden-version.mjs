// The engine version changes whenever a golden hash changes (PLAN.md §3).
// Compares crates/engine/golden.json with every committed version of it: if
// one has the same engine version and another fingerprint, fails. So the
// check holds after a commit too, and in CI (which needs the whole history:
// a shallow clone fails). Run by scripts/test.sh.

import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";

const path = "crates/engine/golden.json";
const git = (...args) => execFileSync("git", args, { encoding: "utf8", stdio: ["ignore", "pipe", "pipe"] });
const fail = (message) => {
  console.error(message);
  process.exit(1);
};
/** JSON with sorted keys, so key order doesn't count as a change. */
const canonical = (v) =>
  v && typeof v === "object" && !Array.isArray(v)
    ? `{${Object.keys(v)
        .sort()
        .map((k) => `${JSON.stringify(k)}:${canonical(v[k])}`)
        .join(",")}}`
    : Array.isArray(v)
      ? `[${v.map(canonical).join(",")}]`
      : JSON.stringify(v);

const current = JSON.parse(readFileSync(path, "utf8"));

try {
  git("rev-parse", "--verify", "-q", "HEAD");
} catch (e) {
  if (e.status !== 1) fail(`git failed: ${e.stderr || e.message}`);
  console.log("no commits yet: nothing to compare");
  process.exit(0);
}
let commits;
try {
  if (git("rev-parse", "--is-shallow-repository").trim() === "true") {
    fail("a shallow clone: the check needs every committed golden.json (in CI, fetch-depth: 0)");
  }
  commits = git("log", "--format=%H", "--", path).split("\n").filter(Boolean);
} catch (e) {
  fail(`git failed: ${e.stderr || e.message}`);
}

const conflicts = [];
let compared = 0;
for (const commit of commits) {
  let committed;
  try {
    if (git("ls-tree", commit, "--", path).trim() === "") continue; // the commit removed the file
    committed = JSON.parse(git("show", `${commit}:${path}`));
  } catch (e) {
    // Unreadable (a partial clone without its remote, a damaged object): refuse, don't skip.
    fail(`${path} of commit ${commit.slice(0, 7)} can't be read: ${e.stderr || e.message}`);
  }
  compared++;
  if (committed.engine === current.engine && canonical(committed.fingerprint) !== canonical(current.fingerprint)) {
    conflicts.push(commit.slice(0, 7));
  }
}
if (conflicts.length > 0) {
  fail(
    `${path}: engine ${current.engine} already has another fingerprint (commits ${conflicts.join(", ")}).\n` +
      "Raise the version in crates/engine/Cargo.toml and emit golden.json again (crates/engine/README.md).",
  );
}
console.log(
  compared === 0
    ? `no committed ${path} yet: nothing to compare (engine ${current.engine})`
    : `engine ${current.engine}: no committed golden.json gives it another fingerprint (${compared} compared)`,
);
