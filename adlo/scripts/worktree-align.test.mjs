import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { formatVerifyFailure, parseArgs, pickSourceBranch } from "./worktree-align.mjs";

test("parseArgs reads branches, --from, --verify and --no-skills-sync", () => {
  assert.deepEqual(parseArgs(["--", "main", "slot-1", "slot-2"]), {
    branches: ["main", "slot-1", "slot-2"],
    from: null,
    skipSkillsSync: false,
    verify: false,
    help: false,
  });
  assert.deepEqual(parseArgs(["main", "slot-1", "--from", "slot-1", "--no-skills-sync"]), {
    branches: ["main", "slot-1"],
    from: "slot-1",
    skipSkillsSync: true,
    verify: false,
    help: false,
  });
  assert.deepEqual(parseArgs(["main", "--verify"]), {
    branches: ["main"],
    from: null,
    skipSkillsSync: false,
    verify: true,
    help: false,
  });
});

test("pickSourceBranch finds the unique advanced branch and already-aligned state", () => {
  const oldSha = "a".repeat(40);
  const newSha = "b".repeat(40);
  const tips = new Map([
    ["main", oldSha],
    ["slot-1", newSha],
    ["slot-2", oldSha],
  ]);
  const ancestors = new Set([
    `${oldSha}->${newSha}`,
    `${oldSha}->${oldSha}`,
    `${newSha}->${newSha}`,
  ]);
  const isAncestor = (a, b) => ancestors.has(`${a}->${b}`);
  assert.deepEqual(pickSourceBranch(tips, isAncestor), {
    branch: "slot-1",
    sha: newSha,
    alreadyAligned: false,
  });
  const aligned = new Map([
    ["main", newSha],
    ["slot-1", newSha],
  ]);
  assert.equal(pickSourceBranch(aligned, isAncestor).alreadyAligned, true);
});

test("formatVerifyFailure keeps only the tail and names the log file", () => {
  const output = ["line1", "line2", "line3", "line4"].join("\n");
  const text = formatVerifyFailure(output, "/tmp/verify.log", 2);
  assert.match(text, /main check:repo failed \(log: \/tmp\/verify\.log\)/);
  assert.match(text, /line3\nline4$/);
  assert.doesNotMatch(text, /line1/);
});

test("worktree-align names checks and terminates hung verification processes", () => {
  const source = readFileSync(new URL("./worktree-align.mjs", import.meta.url), "utf8");
  const checks = source.slice(
    source.indexOf("for (const [name, args, timeout]"),
    source.indexOf("if (options.verify)"),
  );
  assert.match(checks, /timeout,/);
  assert.match(checks, /killSignal: "SIGKILL"/);
  assert.match(checks, /checking \$\{label\}/);
  assert.match(checks, /\["local-worktrees-sync\.mjs", \["--audit"\], 30_000\]/);
  assert.match(source, /result\.status \?\? result\.error\?\.code/);
});

test("pickSourceBranch rejects divergence and bad explicit --from", () => {
  const a = "a".repeat(40);
  const b = "b".repeat(40);
  const tips = new Map([
    ["main", a],
    ["slot-1", b],
  ]);
  const isAncestor = (x, y) => x === y;
  const diverged = pickSourceBranch(tips, isAncestor).error;
  assert.match(diverged, /branch tips diverged/);
  assert.match(diverged, /worktree:merge/);
  assert.match(diverged, /parallel-branch-development\/SKILL\.md §5\.2/);
  assert.match(pickSourceBranch(tips, isAncestor, "slot-1").error, /not a descendant/);
  assert.match(pickSourceBranch(tips, isAncestor, "nope").error, /must be one of/);
});
