import test from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import {
  chooseSkillWinner,
  newestMtimeMs,
  planWorktreeSkills,
  snapshotSkill,
  sameDesired,
} from "./skills-worktrees-sync.mjs";

function makeWorktrees() {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), "adl-skill-worktrees-"));
  const worktrees = ["main", "slot-1", "slot-2"].map((name) => {
    const dir = path.join(root, name);
    fs.mkdirSync(dir, { recursive: true });
    return { path: dir, branch: name };
  });
  return { root, worktrees };
}

function writeSkill(worktree, skill, rel, content, mtimeMs) {
  const file = path.join(worktree.path, ".agents/skills", skill, rel);
  fs.mkdirSync(path.dirname(file), { recursive: true });
  fs.writeFileSync(file, content);
  if (mtimeMs !== undefined) fs.utimesSync(file, new Date(mtimeMs), new Date(mtimeMs));
  return file;
}

function writeMirror(worktree, tree, skill, rel, content, mtimeMs) {
  const file = path.join(worktree.path, tree, skill, rel);
  fs.mkdirSync(path.dirname(file), { recursive: true });
  fs.writeFileSync(file, content);
  if (mtimeMs !== undefined) fs.utimesSync(file, new Date(mtimeMs), new Date(mtimeMs));
  return file;
}

test("newestMtimeMs reads the newest file inside a skill tree", () => {
  const { root, worktrees } = makeWorktrees();
  try {
    writeSkill(worktrees[0], "demo", "SKILL.md", "a\n", 1_000);
    writeSkill(worktrees[0], "demo", "references/a.md", "b\n", 2_000);
    writeSkill(worktrees[0], "demo", "references/b.md", "c\n", 3_000);
    assert.equal(newestMtimeMs(path.join(worktrees[0].path, ".agents/skills/demo")), 3_000);
  } finally {
    fs.rmSync(root, { recursive: true, force: true });
  }
});

test("chooseSkillWinner selects the newest tree copy and reports same-time conflicts", () => {
  const { root, worktrees } = makeWorktrees();
  try {
    writeSkill(worktrees[0], "demo", "SKILL.md", "old\n", 1_000);
    writeSkill(worktrees[1], "demo", "SKILL.md", "new\n", 9_000);
    writeSkill(worktrees[2], "demo", "SKILL.md", "old\n", 1_000);
    const snapshots = worktrees.map((worktree) => snapshotSkill(worktree, "demo"));
    const { winner, conflict } = chooseSkillWinner(snapshots);
    assert.equal(conflict, null);
    assert.equal(winner.worktree.branch, "slot-1");
    assert.ok(sameDesired(winner.desired, snapshots[1].desired));

    writeSkill(worktrees[2], "demo", "SKILL.md", "other\n", 9_000);
    const conflictSnapshots = worktrees.map((worktree) => snapshotSkill(worktree, "demo"));
    const tie = chooseSkillWinner(conflictSnapshots);
    assert.equal(tie.winner, null);
    assert.equal(tie.conflict.length, 2);
  } finally {
    fs.rmSync(root, { recursive: true, force: true });
  }
});

test("planWorktreeSkills syncs all three trees, deletions, mirrors, and removed orphans", () => {
  const { root, worktrees } = makeWorktrees();
  try {
    writeSkill(worktrees[1], "demo", "SKILL.md", "new\n", 9_000);
    writeSkill(worktrees[1], "demo", "extra.md", "new file\n", 9_000);
    writeSkill(worktrees[0], "demo", "SKILL.md", "old\n", 1_000);
    writeSkill(worktrees[0], "demo", "removed.md", "gone\n", 1_000);
    writeMirror(worktrees[0], ".opencode/skills", "demo", "SKILL.md", "old\n", 1_000);
    writeMirror(worktrees[2], ".trae/skills", "demo", "SKILL.md", "old\n", 1_000);
    writeSkill(worktrees[2], "retired", "SKILL.md", "obsolete\n", 1_000);

    const plan = planWorktreeSkills(worktrees, { lockNames: new Set(["demo"]) });
    assert.equal(plan.conflicts.length, 0);
    const targets = plan.plans.map((item) => `${item.worktree.branch}:${item.tree}`);
    assert.ok(targets.includes("main:.agents/skills"));
    assert.ok(targets.includes("main:.opencode/skills"));
    assert.ok(targets.includes("slot-2:.agents/skills"));
    assert.ok(targets.includes("slot-2:.trae/skills"));

    const mainAgents = plan.plans.find(
      (item) => item.worktree.branch === "main" && item.tree === ".agents/skills",
    );
    assert.equal(
      mainAgents.plan.removes.includes("removed.md"),
      true,
      "deleted upstream files must be pruned in stale worktrees",
    );
    assert.ok(
      plan.removals.some((item) => item.name === "retired" && item.worktree.branch === "slot-2"),
      "orphan skill dirs must be removed as retired leftovers",
    );
  } finally {
    fs.rmSync(root, { recursive: true, force: true });
  }
});
