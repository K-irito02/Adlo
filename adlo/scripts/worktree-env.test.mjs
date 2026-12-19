import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

test("worktree:env prints the shared active-claim messages", () => {
  const source = readFileSync(new URL("./worktree-env.mjs", import.meta.url), "utf8");
  assert.match(source, /activeClaimMessages\(foreign, \{ allowShared \}\)/);
  assert.match(source, /for \(const message of claimMessages\)/);
  assert.match(source, /process\.exitCode = 2/);
});

test("activeClaimMessages gives actionable reuse and close commands", async () => {
  const { activeClaimMessages } = await import("./worktree-registry.mjs");
  const messages = activeClaimMessages(
    [{ name: "old", record: { session: "old" }, ageMs: 1000, stale: false }],
    { allowShared: false },
  );
  const text = messages.join("\n");
  assert.match(text, /another active session claims this worktree: old/);
  assert.match(text, /worktree:session -- claim <session-name> --force/);
  assert.match(text, /--allow-shared/);
  assert.match(text, /worktree:session -- close <old-session> --status done/);
});

test("worktree:env points a missing slot registry at the claim command and directory", () => {
  const source = readFileSync(new URL("./worktree-env.mjs", import.meta.url), "utf8");
  assert.match(source, /isPoolWorktree && registry === "missing"/);
  assert.match(source, /worktree:session -- claim/);
  assert.match(source, /worktree:session -- --help/);
  assert.match(source, /sessionsDirFor\(toplevel\)/);
});

test("worktree:env --all surfaces cross-worktree skill drift and fix command", () => {
  const source = readFileSync(new URL("./worktree-env.mjs", import.meta.url), "utf8");
  assert.match(source, /planWorktreeSkills\(worktrees\)/);
  assert.match(source, /skills:worktrees:sync/);
  assert.match(source, /"skills"\.padEnd/);
});
