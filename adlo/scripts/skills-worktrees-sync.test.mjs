import test from "node:test";
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import {
  backupOrphanDirs,
  chooseSkillWinner,
  newestMtimeMs,
  parseDirtySkillNames,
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

    const plan = planWorktreeSkills(worktrees, {
      lockNames: new Set(["demo"]),
      digestCache: false,
    });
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
      plan.orphans.some((item) => item.name === "retired" && item.worktree.branch === "slot-2"),
      "orphan skill dirs must be reported for explicit retired cleanup",
    );
  } finally {
    fs.rmSync(root, { recursive: true, force: true });
  }
});

test("parseDirtySkillNames extracts changed skill names from porcelain status", () => {
  const names = parseDirtySkillNames(
    [
      " M .agents/skills/parallel-branch-development/SKILL.md",
      "?? .opencode/skills/new-skill/SKILL.md",
      "?? docs/unrelated.md",
    ].join("\n"),
  );
  assert.deepEqual([...names].sort(), ["new-skill", "parallel-branch-development"]);
});

test("backupOrphanDirs copies orphan directories before pruning", () => {
  const { root, worktrees } = makeWorktrees();
  try {
    writeSkill(worktrees[1], "retired", "SKILL.md", "old\n");
    const dir = path.join(worktrees[1].path, ".agents/skills/retired");
    const backupRoot = path.join(root, "backups");
    const backups = backupOrphanDirs(
      [{ name: "retired", worktree: worktrees[1], tree: ".agents/skills", dir }],
      { backupRoot, stamp: "test" },
    );
    assert.equal(backups.length, 1);
    assert.equal(fs.existsSync(path.join(backups[0].backup, "SKILL.md")), true);
    assert.equal(fs.readFileSync(path.join(backups[0].backup, "SKILL.md"), "utf8"), "old\n");
    assert.equal(fs.existsSync(path.join(dir, "SKILL.md")), true);
  } finally {
    fs.rmSync(root, { recursive: true, force: true });
  }
});

test("dirty tracked project skills are conflicts, not copied across aligned worktrees", () => {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), "adl-skill-worktrees-git-"));
  try {
    const runGit = (cwd, args) => {
      const result = spawnSync("git", args, { cwd, encoding: "utf8" });
      assert.equal(result.status, 0, `git ${args.join(" ")} failed: ${result.stderr}`);
    };
    const main = path.join(root, "main");
    fs.mkdirSync(main);
    runGit(root, ["init", "-q", main]);
    runGit(main, ["config", "user.email", "test@example.com"]);
    runGit(main, ["config", "user.name", "Test"]);
    writeSkill({ path: main }, "proj", "SKILL.md", "v1\n");
    runGit(main, ["add", ".agents/skills/proj/SKILL.md"]);
    runGit(main, ["commit", "-q", "-m", "init"]);
    const slot1 = path.join(root, "slot-1");
    const slot2 = path.join(root, "slot-2");
    runGit(main, ["worktree", "add", "-q", "-b", "slot-1", slot1]);
    runGit(main, ["worktree", "add", "-q", "-b", "slot-2", slot2]);
    fs.writeFileSync(path.join(slot1, ".agents/skills/proj/SKILL.md"), "dirty\n");

    const worktrees = [
      { path: main, branch: "main" },
      { path: slot1, branch: "slot-1" },
      { path: slot2, branch: "slot-2" },
    ];
    const plan = planWorktreeSkills(worktrees, { lockNames: new Set(), digestCache: false });
    assert.ok(
      plan.conflicts.some(
        (conflict) => conflict.name === "proj" && conflict.reason === "dirty-worktree",
      ),
    );
    assert.equal(
      plan.plans.some((item) => item.name === "proj"),
      false,
    );
  } finally {
    fs.rmSync(root, { recursive: true, force: true });
  }
});
