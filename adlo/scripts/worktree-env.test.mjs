import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

test("worktree:env prints the shared active-claim messages", () => {
  const source = readFileSync(new URL("./worktree-env.mjs", import.meta.url), "utf8");
  assert.match(source, /activeClaimMessages\(foreign, \{ allowShared \}\)/);
  assert.match(source, /for \(const message of claimMessages\)/);
  assert.match(source, /process\.exitCode = 2/);
});

test("worktree:env points a missing registry at the claim command and directory", () => {
  const source = readFileSync(new URL("./worktree-env.mjs", import.meta.url), "utf8");
  assert.match(source, /registry === "missing"/);
  assert.match(source, /worktree:session -- claim/);
  assert.match(source, /sessionsDirFor\(toplevel\)/);
});

test("worktree:env --all surfaces cross-worktree skill drift and fix command", () => {
  const source = readFileSync(new URL("./worktree-env.mjs", import.meta.url), "utf8");
  assert.match(source, /planWorktreeSkills\(worktrees\)/);
  assert.match(source, /skills:worktrees:sync/);
  assert.match(source, /"skills"\.padEnd/);
});
