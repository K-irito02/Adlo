import test from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { collectCopies, listFiles, parseWorktrees, planSync } from "./local-docs-sync.mjs";

function tempWorktrees() {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), "adl-local-docs-"));
  const trees = ["main", "slot-1", "slot-2"].map((name) => {
    const dir = path.join(root, name);
    fs.mkdirSync(path.join(dir, "docs", "roadmap"), { recursive: true });
    return { path: dir, branch: name };
  });
  return { root, trees };
}

function writeCopy(tree, name, content, mtimeMs) {
  const file = path.join(tree.path, "docs", "roadmap", name);
  fs.writeFileSync(file, content);
  if (mtimeMs !== undefined) fs.utimesSync(file, new Date(mtimeMs), new Date(mtimeMs));
  return file;
}

test("parseWorktrees reads path and branch from porcelain output", () => {
  const parsed = parseWorktrees(
    [
      "worktree E:/repo",
      "HEAD abc123",
      "branch refs/heads/main",
      "",
      "worktree E:/repo-wt/slot-1",
      "HEAD def456",
      "branch refs/heads/slot-1",
      "",
    ].join("\n"),
  );
  assert.equal(parsed.length, 2);
  assert.equal(parsed[0].path, "E:/repo");
  assert.equal(parsed[0].branch, "main");
  assert.equal(parsed[1].branch, "slot-1");
});

test("listFiles returns relative paths and tolerates a missing dir", () => {
  const { root, trees } = tempWorktrees();
  try {
    writeCopy(trees[0], "A.md", "a\n");
    assert.deepEqual(listFiles(path.join(trees[0].path, "docs", "roadmap")), ["A.md"]);
    assert.deepEqual(listFiles(path.join(root, "nope")), []);
  } finally {
    fs.rmSync(root, { recursive: true, force: true });
  }
});

test("identical copies are reported as aligned with no action", () => {
  const { root, trees } = tempWorktrees();
  try {
    for (const tree of trees) writeCopy(tree, "FUTURE-ROADMAP.md", "same\n");
    const copies = collectCopies(trees, ["docs/roadmap"]);
    const plan = planSync(copies);
    assert.deepEqual(plan.aligned, ["docs/roadmap/FUTURE-ROADMAP.md"]);
    assert.equal(plan.conflicts.length, 0);
    assert.equal(plan.actions.length, 0);
  } finally {
    fs.rmSync(root, { recursive: true, force: true });
  }
});

test("the newest copy wins and the older copies are marked stale", () => {
  const { root, trees } = tempWorktrees();
  try {
    writeCopy(trees[0], "FUTURE-ROADMAP.md", "old\n", 1_000_000);
    writeCopy(trees[1], "FUTURE-ROADMAP.md", "new\n", 9_000_000);
    writeCopy(trees[2], "FUTURE-ROADMAP.md", "old\n", 1_000_000);
    const plan = planSync(collectCopies(trees, ["docs/roadmap"]));
    assert.equal(plan.conflicts.length, 0);
    const targets = plan.actions.filter((a) => a.target !== null);
    assert.equal(targets.length, 2);
    assert.ok(targets.every((a) => a.source.includes(`${path.sep}slot-1${path.sep}`)));
    assert.ok(targets.every((a) => a.reason === "stale"));
  } finally {
    fs.rmSync(root, { recursive: true, force: true });
  }
});

test("equal mtimes with different content are a conflict, not an overwrite", () => {
  const { root, trees } = tempWorktrees();
  try {
    writeCopy(trees[0], "FUTURE-ROADMAP.md", "left\n", 5_000_000);
    writeCopy(trees[1], "FUTURE-ROADMAP.md", "right\n", 5_000_000);
    const plan = planSync(collectCopies(trees, ["docs/roadmap"]));
    assert.equal(plan.conflicts.length, 1);
    assert.equal(plan.actions.filter((a) => a.target !== null).length, 0);
  } finally {
    fs.rmSync(root, { recursive: true, force: true });
  }
});

test("a file missing from some worktrees is reported as a missing copy", () => {
  const { root, trees } = tempWorktrees();
  try {
    writeCopy(trees[0], "FUTURE-ROADMAP.md", "only-here\n");
    const plan = planSync(collectCopies(trees, ["docs/roadmap"]));
    assert.equal(plan.actions.length, 1);
    assert.equal(plan.actions[0].target, null);
    assert.equal(plan.actions[0].reason, "missing-copy");
  } finally {
    fs.rmSync(root, { recursive: true, force: true });
  }
});
