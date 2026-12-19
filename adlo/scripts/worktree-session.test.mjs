import test from "node:test";
import assert from "node:assert/strict";
import {
  classifyActiveClaims,
  delegatedCommitHint,
  isCodePath,
  parseArgs,
  remainingActiveHint,
} from "./worktree-session.mjs";

test("code commits require a worktree session; docs/rules do not", () => {
  for (const file of [
    "adlo/frontend/src/app/App.tsx",
    "adlo/crates/server/src/main.rs",
    "adlo/scripts/worktree-session.mjs",
    "adlo/package.json",
    "adlo/frontend/package.json",
    "adlo/Cargo.toml",
    "adlo/pnpm-lock.yaml",
    ".husky/pre-commit",
  ]) {
    assert.equal(isCodePath(file), true, file);
  }
  for (const file of [
    "docs/architecture/reviews/README.md",
    "adlo/docs/architecture/x.md",
    ".agents/rules/commands.md",
    "README.md",
    "adlo/frontend/src/styles/vendor/x.css.md",
  ]) {
    assert.equal(isCodePath(file), false, file);
  }
});

test("classifyActiveClaims separates own and foreign active entries", () => {
  const active = [
    { name: "old", record: { session: "old", owner: "other" } },
    { name: "mine", record: { session: "mine", owner: "self" } },
  ];
  const split = classifyActiveClaims(active, "self");
  assert.deepEqual(
    split.self.map((entry) => entry.name),
    ["mine"],
  );
  assert.deepEqual(
    split.foreign.map((entry) => entry.name),
    ["old"],
  );
  assert.deepEqual(classifyActiveClaims(active, ""), { self: [], foreign: [] });
});

test("delegatedCommitHint prints commit-only owner env for subagent retries", () => {
  assert.equal(delegatedCommitHint([]), null);
  assert.match(
    delegatedCommitHint([{ name: "mine", record: { owner: "ses_parent" } }]),
    /OPENCODE_SESSION_ID=ses_parent \(commit-only env\)/,
  );
});

test("remainingActiveHint tells how to retire leftover active claims", () => {
  assert.deepEqual(remainingActiveHint([]), []);
  const hint = remainingActiveHint([{ name: "old", record: { session: "old" } }]);
  assert.match(hint[0], /other active claim\(s\) remain: old/);
  assert.match(hint[1], /worktree:session -- close <old-session> --status done/);
  assert.match(hint[2], /worktree:sessions -- --stale-only/);
});

test("help commands and --help request usage output", () => {
  for (const argv of [["--help"], ["-h"], ["help"]]) {
    const parsed = parseArgs(argv);
    assert.equal(parsed.help, true, argv.join(" "));
    assert.equal(parsed.command, "help", argv.join(" "));
  }
  assert.equal(parseArgs(["claim", "x", "--help"]).help, true);
});
