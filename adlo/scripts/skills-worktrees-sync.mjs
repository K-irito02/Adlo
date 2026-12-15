#!/usr/bin/env node
/**
 * 技能目录跨工作树对齐。
 *
 * 规则与 `local-docs-sync.mjs` 对齐，但按「技能整树」处理（新增/修改/删除/镜像）：
 * - 第三方技能仍在 `.gitignore` 里保持不入库；项目自建技能仍随 git 跟踪。
 * - 每个技能以各工作树 `.agents/skills/<name>` 中**最近修改**的副本为源；
 *   mtime 相同（±1s）且内容不同 → 冲突，不覆盖并返回非零退出码。
 * - 同步整棵树到所有工作树的 `.agents/skills`、`.opencode/skills`、`.trae/skills`，
 *   包含新增/修改/删除文件与退役残留清理；junction（如 media 的 video-shotcraft）保持不动。
 * - 项目自建技能是 git 跟踪文件：只有当所有工作树 HEAD 对齐时才参与同步（分支未对齐时
 *   由 git 自己管理，避免把未合并内容复制到别的分支）。
 * - 单工作树（CI / 全新检出）自动跳过，与 `check:local-docs` 一致。
 *
 * 用法：
 *   node adlo/scripts/skills-worktrees-sync.mjs            # 对齐
 *   node adlo/scripts/skills-worktrees-sync.mjs --check    # 只报告，分叉时退出码 1
 */
import fs from "node:fs";
import path from "node:path";
import process from "node:process";
import { execFileSync } from "node:child_process";
import { fileURLToPath } from "node:url";
import { parseWorktrees } from "./local-docs-sync.mjs";
import { buildDesiredTree, commitTreePlans, planTreeWrite } from "./skills-sync.mjs";

const scriptDir = path.dirname(fileURLToPath(import.meta.url));
const repoRoot = path.resolve(scriptDir, "../..");

export const SKILL_TREES = [".agents/skills", ".opencode/skills", ".trae/skills"];
const MTIME_TOLERANCE_MS = 1000;

export function isLinkedDir(fullPath) {
  try {
    return fs.lstatSync(fullPath).isSymbolicLink();
  } catch {
    return false;
  }
}

/** 目录内文件的最新 mtime（跳过 `.git` 与 junction/符号链接）。 */
export function newestMtimeMs(root) {
  let newest = 0;
  const walk = (dir) => {
    for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
      const full = path.join(dir, entry.name);
      if (isLinkedDir(full) || entry.name === ".git") continue;
      if (entry.isDirectory()) {
        walk(full);
      } else if (entry.isFile()) {
        newest = Math.max(newest, fs.statSync(full).mtimeMs);
      }
    }
  };
  if (fs.existsSync(root)) walk(root);
  return newest;
}

/** 读取一个技能的 `.agents` 快照（缺目录/链接目录返回 null）。 */
export function snapshotSkill(worktree, name) {
  const dir = path.join(worktree.path, ".agents/skills", name);
  if (!fs.existsSync(dir) || isLinkedDir(dir)) return null;
  const { desired } = buildDesiredTree(dir, [], {
    label: `${worktree.branch ?? worktree.path}/${name}`,
  });
  return {
    worktree,
    name,
    desired,
    mtimeMs: newestMtimeMs(dir),
  };
}

export function sameDesired(a, b) {
  if (a.size !== b.size) return false;
  for (const [rel, info] of a) {
    if (!b.has(rel) || b.get(rel).digest !== info.digest) return false;
  }
  return true;
}

/** 选择最近修改的副本；同一时间窗口内不同内容 → 冲突。 */
export function chooseSkillWinner(snapshots, toleranceMs = MTIME_TOLERANCE_MS) {
  if (snapshots.length === 0) return { winner: null, conflict: null };
  const first = snapshots[0];
  if (snapshots.every((snapshot) => sameDesired(snapshot.desired, first.desired))) {
    return { winner: first, conflict: null };
  }
  const newest = Math.max(...snapshots.map((snapshot) => snapshot.mtimeMs));
  const winners = snapshots.filter((snapshot) => newest - snapshot.mtimeMs <= toleranceMs);
  const winner = winners[0];
  const conflict = winners.some((candidate) => !sameDesired(candidate.desired, winner.desired));
  if (conflict) {
    return {
      winner: null,
      conflict: winners.map((candidate) => ({
        worktree: candidate.worktree.path,
        branch: candidate.worktree.branch,
      })),
    };
  }
  return { winner, conflict: null };
}

function listNonLinkedDirs(root) {
  if (!fs.existsSync(root)) return [];
  return fs
    .readdirSync(root, { withFileTypes: true })
    .filter((entry) => entry.isDirectory() && !isLinkedDir(path.join(root, entry.name)))
    .map((entry) => entry.name)
    .sort();
}

function listLinkedDirs(root) {
  if (!fs.existsSync(root)) return [];
  return fs
    .readdirSync(root, { withFileTypes: true })
    .filter((entry) => isLinkedDir(path.join(root, entry.name)))
    .map((entry) => entry.name)
    .sort();
}

function trackedSkillNames(worktree) {
  try {
    const output = execFileSync("git", ["-C", worktree.path, "ls-files", "--", ".agents/skills"], {
      encoding: "utf8",
      stdio: ["ignore", "pipe", "ignore"],
    });
    const names = new Set();
    for (const file of output.split(/\r?\n/)) {
      const match = /^\.agents\/skills\/([^/]+)\//.exec(file.trim());
      if (match) names.add(match[1]);
    }
    return names;
  } catch {
    return new Set();
  }
}

function worktreeHead(worktree) {
  try {
    return execFileSync("git", ["-C", worktree.path, "rev-parse", "HEAD"], {
      encoding: "utf8",
      stdio: ["ignore", "pipe", "ignore"],
    }).trim();
  } catch {
    return "";
  }
}

function readLockNames() {
  const lockPath = path.join(repoRoot, ".agents/.skill-lock.json");
  if (!fs.existsSync(lockPath)) return new Set();
  try {
    const lock = JSON.parse(fs.readFileSync(lockPath, "utf8"));
    return new Set(Object.keys(lock.skills ?? {}));
  } catch {
    return new Set();
  }
}

function formatChangeCounts(plan) {
  const counts = { added: 0, modified: 0, removed: 0 };
  for (const change of plan.changes) counts[change.kind] += 1;
  const parts = [];
  if (counts.added) parts.push(`+${counts.added}`);
  if (counts.modified) parts.push(`~${counts.modified}`);
  if (counts.removed) parts.push(`-${counts.removed}`);
  return parts.join(" ") || "no file changes";
}

export function planWorktreeSkills(worktrees, options = {}) {
  const lockNames = options.lockNames ?? readLockNames();
  const tracked = new Set();
  for (const worktree of worktrees) {
    for (const name of trackedSkillNames(worktree)) tracked.add(name);
  }
  const heads = worktrees.map(worktreeHead);
  const headsAligned =
    heads.length > 0 && heads[0] !== "" && heads.every((head) => head === heads[0]);

  const names = new Set();
  const linkedNames = new Set();
  for (const worktree of worktrees) {
    for (const tree of SKILL_TREES) {
      const root = path.join(worktree.path, tree);
      for (const name of listNonLinkedDirs(root)) names.add(name);
      for (const name of listLinkedDirs(root)) linkedNames.add(name);
    }
  }

  const plans = [];
  const removals = [];
  const conflicts = [];
  const skipped = [];
  const aligned = [];
  let totalSkills = 0;

  for (const name of [...names].sort()) {
    if (linkedNames.has(name)) {
      skipped.push({ name, reason: "linked" });
      continue;
    }
    const isThirdParty = lockNames.has(name);
    const isTrackedProject = !isThirdParty && tracked.has(name);
    if (!isThirdParty && !isTrackedProject) {
      totalSkills += 1;
      for (const worktree of worktrees) {
        for (const tree of SKILL_TREES) {
          const dir = path.join(worktree.path, tree, name);
          if (fs.existsSync(dir) && !isLinkedDir(dir)) {
            removals.push({ name, worktree, tree, dir });
          }
        }
      }
      continue;
    }
    if (isTrackedProject && !headsAligned) {
      skipped.push({ name, reason: "heads-differ" });
      continue;
    }

    totalSkills += 1;
    const snapshots = worktrees.map((worktree) => snapshotSkill(worktree, name)).filter(Boolean);
    if (snapshots.length === 0) {
      skipped.push({ name, reason: "no-agents-copy" });
      continue;
    }
    const { winner, conflict } = chooseSkillWinner(snapshots);
    if (conflict) {
      conflicts.push({ name, worktrees: conflict });
      continue;
    }

    let skillPlans = 0;
    for (const worktree of worktrees) {
      for (const tree of SKILL_TREES) {
        const dest = path.join(worktree.path, tree, name);
        if (fs.existsSync(dest) && isLinkedDir(dest)) continue;
        const plan = planTreeWrite(winner.desired, dest);
        if (plan.changes.length > 0) {
          plans.push({ name, worktree, tree, plan });
          skillPlans += 1;
        }
      }
    }
    if (skillPlans === 0 && removals.every((item) => item.name !== name)) {
      aligned.push(name);
    }
  }

  return { plans, removals, conflicts, skipped, aligned, totalSkills };
}

function parseArgs(argv) {
  let check = false;
  for (const arg of argv) {
    if (arg === "--check") check = true;
    else if (arg === "--help" || arg === "-h") return { help: true };
    else throw new Error(`unknown argument: ${arg}`);
  }
  return { check };
}

export function main(argv = process.argv.slice(2)) {
  const args = parseArgs(argv);
  if (args.help) {
    console.log("用法：node adlo/scripts/skills-worktrees-sync.mjs [--check]");
    return 0;
  }
  const porcelain = execFileSync("git", ["worktree", "list", "--porcelain"], {
    cwd: repoRoot,
    encoding: "utf8",
  });
  const worktrees = parseWorktrees(porcelain);
  if (worktrees.length <= 1) {
    console.log(`[skills-worktrees] 只有 ${worktrees.length} 棵工作树，跳过同步`);
    return 0;
  }

  const plan = planWorktreeSkills(worktrees);
  console.log(
    `[skills-worktrees] 工作树 ${worktrees.length} 棵；技能 ${plan.totalSkills} 个；已对齐 ${plan.aligned.length} 个`,
  );
  for (const conflict of plan.conflicts) {
    console.error(
      `[skills-worktrees] 冲突 ${conflict.name}：${conflict.worktrees
        .map((item) => item.branch ?? item.worktree)
        .join(" / ")}（同刻修改且内容不同，未自动覆盖）`,
    );
  }
  for (const item of plan.skipped) {
    if (item.reason !== "linked") {
      console.log(`[skills-worktrees] 跳过 ${item.name}（${item.reason}）`);
    }
  }

  const pending = plan.plans;
  if (pending.length === 0 && plan.removals.length === 0) {
    console.log("[skills-worktrees] 全部一致，无需写入");
    return plan.conflicts.length ? 1 : 0;
  }
  if (args.check) {
    console.error("[skills-worktrees] 以下副本需要对齐（--check 模式未写入）：");
    for (const item of pending) {
      console.error(
        `  ${item.name} → ${item.worktree.branch ?? item.worktree.path}:${item.tree} (${formatChangeCounts(item.plan)})`,
      );
    }
    for (const item of plan.removals) {
      console.error(
        `  退役残留 ${item.name} → ${item.worktree.branch ?? item.worktree.path}:${item.tree}`,
      );
    }
    return 1;
  }

  commitTreePlans(pending.map((item) => item.plan));
  for (const item of plan.removals) {
    fs.rmSync(item.dir, { recursive: true, force: true });
  }
  for (const item of pending) {
    console.log(
      `[skills-worktrees] 同步 ${item.name} → ${item.worktree.branch ?? item.worktree.path}:${item.tree} (${formatChangeCounts(item.plan)})`,
    );
  }
  for (const item of plan.removals) {
    console.log(
      `[skills-worktrees] 移除退役残留 ${item.name} → ${item.worktree.branch ?? item.worktree.path}:${item.tree}`,
    );
  }
  return plan.conflicts.length ? 1 : 0;
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  try {
    process.exitCode = main(process.argv.slice(2));
  } catch (error) {
    console.error(`[skills-worktrees] 失败：${error.message}`);
    process.exitCode = 1;
  }
}
