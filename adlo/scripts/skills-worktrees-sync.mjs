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
import { createDigestCache } from "./skills-digest-cache.mjs";
import { buildDesiredTree, commitTreePlans, planTreeWrite } from "./skills-sync.mjs";

const scriptDir = path.dirname(fileURLToPath(import.meta.url));
const repoRoot = path.resolve(scriptDir, "../..");

export const SKILL_TREES = [".agents/skills", ".opencode/skills", ".trae/skills"];
const CHANGE_MARK = { added: "+", modified: "~", removed: "-" };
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
export function snapshotSkill(worktree, name, options = {}) {
  const dir = path.join(worktree.path, ".agents/skills", name);
  if (!fs.existsSync(dir) || isLinkedDir(dir)) return null;
  const { desired, newestMtimeMs: mtimeMs } = buildDesiredTree(dir, [], {
    label: `${worktree.branch ?? worktree.path}/${name}`,
    digestCache: options.digestCache ?? null,
  });
  return {
    worktree,
    name,
    desired,
    mtimeMs,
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

/** Parse `git status --porcelain` output restricted to skill dirs into skill names. */
export function parseDirtySkillNames(porcelain) {
  const names = new Set();
  for (const raw of porcelain.split(/\r?\n/)) {
    const line = raw.trimEnd();
    if (!line) continue;
    let pathPart = line.slice(3).trim();
    const arrow = pathPart.indexOf(" -> ");
    if (arrow >= 0) pathPart = pathPart.slice(arrow + 4);
    pathPart = pathPart.replace(/^"|"$/g, "");
    const match = /^(?:\.agents|\.opencode|\.trae)\/skills\/([^/]+)\//.exec(pathPart);
    if (match) names.add(match[1]);
  }
  return names;
}

function dirtyTrackedSkillNames(worktree) {
  try {
    const output = execFileSync(
      "git",
      [
        "-C",
        worktree.path,
        "status",
        "--porcelain",
        "--",
        ".agents/skills",
        ".opencode/skills",
        ".trae/skills",
      ],
      { encoding: "utf8", stdio: ["ignore", "pipe", "ignore"] },
    );
    return parseDirtySkillNames(output);
  } catch {
    return new Set();
  }
}

function safePathSegment(value) {
  return value.replace(/[^a-zA-Z0-9._-]+/g, "_");
}

/** Backup orphan skill directories before explicit pruning. */
export function backupOrphanDirs(orphans, options = {}) {
  if (orphans.length === 0) return [];
  const stamp = options.stamp ?? new Date().toISOString().replace(/[:.]/g, "-");
  const backupRoot =
    options.backupRoot ?? path.join(repoRoot, "adlo/.adl-instance/skills-worktrees-orphans", stamp);
  const backups = [];
  for (const item of orphans) {
    if (!fs.existsSync(item.dir)) continue;
    const worktreeName = safePathSegment(item.worktree.branch ?? path.basename(item.worktree.path));
    const treeName = safePathSegment(item.tree.split("/")[0].replace(/^\./, ""));
    const backupDir = path.join(backupRoot, worktreeName, treeName, item.name);
    fs.mkdirSync(path.dirname(backupDir), { recursive: true });
    fs.cpSync(item.dir, backupDir, { recursive: true });
    backups.push({ ...item, backup: backupDir });
  }
  return backups;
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
  const digestCache =
    options.digestCache === false ? null : (options.digestCache ?? createDigestCache());
  try {
    return planWorktreeSkillsWithCache(worktrees, options, digestCache);
  } finally {
    digestCache?.flush?.();
  }
}

function planWorktreeSkillsWithCache(worktrees, options, digestCache) {
  const lockNames = options.lockNames ?? readLockNames();
  const tracked = new Set();
  for (const worktree of worktrees) {
    for (const name of trackedSkillNames(worktree)) tracked.add(name);
  }
  const heads = worktrees.map(worktreeHead);
  const headsAligned =
    heads.length > 0 && heads[0] !== "" && heads.every((head) => head === heads[0]);
  const dirtyByWorktree = headsAligned
    ? new Map(worktrees.map((worktree) => [worktree.path, dirtyTrackedSkillNames(worktree)]))
    : new Map();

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
  const orphans = [];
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
            orphans.push({ name, worktree, tree, dir });
          }
        }
      }
      continue;
    }
    if (isTrackedProject && !headsAligned) {
      skipped.push({ name, reason: "heads-differ" });
      continue;
    }
    if (isTrackedProject) {
      const dirtyWorktrees = worktrees.filter((worktree) =>
        dirtyByWorktree.get(worktree.path).has(name),
      );
      if (dirtyWorktrees.length > 0) {
        conflicts.push({
          name,
          reason: "dirty-worktree",
          worktrees: dirtyWorktrees.map((worktree) => ({
            worktree: worktree.path,
            branch: worktree.branch,
          })),
        });
        continue;
      }
    }

    totalSkills += 1;
    const snapshots = worktrees
      .map((worktree) => snapshotSkill(worktree, name, { digestCache }))
      .filter(Boolean);
    if (snapshots.length === 0) {
      skipped.push({ name, reason: "no-agents-copy" });
      continue;
    }
    const { winner, conflict } = chooseSkillWinner(snapshots);
    if (conflict) {
      conflicts.push({ name, reason: "content", worktrees: conflict });
      continue;
    }

    let skillPlans = 0;
    for (const worktree of worktrees) {
      for (const tree of SKILL_TREES) {
        const dest = path.join(worktree.path, tree, name);
        if (fs.existsSync(dest) && isLinkedDir(dest)) continue;
        const plan = planTreeWrite(winner.desired, dest, { digestCache });
        if (plan.changes.length > 0) {
          plans.push({ name, worktree, tree, plan });
          skillPlans += 1;
        }
      }
    }
    if (skillPlans === 0 && orphans.every((item) => item.name !== name)) {
      aligned.push(name);
    }
  }

  return { plans, orphans, conflicts, skipped, aligned, totalSkills };
}

function printPlanFileChanges(plan, indent = "  ") {
  for (const change of plan.changes) {
    console.log(`${indent}${CHANGE_MARK[change.kind]} ${change.rel}`);
  }
}

function buildReport(plan, options = {}) {
  const lines = [
    "# 跨工作树技能对齐报告",
    "",
    `- 生成时间：${new Date().toISOString()}`,
    `- 待同步：${plan.plans.length} 项；退役残留：${plan.orphans.length} 项；冲突：${plan.conflicts.length} 项`,
  ];
  if (plan.plans.length > 0) {
    lines.push("", "## 同步项", "");
    for (const item of plan.plans) {
      const label = `${item.worktree.branch ?? item.worktree.path}:${item.tree}/${item.name}`;
      lines.push(`### ${label}`, "", `- 变化：${formatChangeCounts(item.plan)}`);
      for (const change of item.plan.changes) {
        lines.push(`  - \`${CHANGE_MARK[change.kind]}\` \`${change.rel}\``);
      }
      lines.push("");
    }
  }
  if (plan.orphans.length > 0) {
    lines.push("## 未跟踪/退役残留", "");
    for (const item of plan.orphans) {
      lines.push(
        `- \`${item.name}\` → \`${item.worktree.branch ?? item.worktree.path}:${item.tree}\`（默认保留；\`--prune-orphans\` 备份后移除）`,
      );
    }
    lines.push("");
  }
  if (plan.conflicts.length > 0) {
    lines.push("## 冲突", "");
    for (const conflict of plan.conflicts) {
      lines.push(
        `- \`${conflict.name}\`（${conflict.reason}）：${conflict.worktrees.map((item) => item.branch ?? item.worktree).join(" / ")}`,
      );
    }
    lines.push("");
  }
  if (options.report) {
    const target = path.resolve(options.report);
    fs.mkdirSync(path.dirname(target), { recursive: true });
    fs.writeFileSync(target, `${lines.join("\n")}\n`, "utf8");
    return target;
  }
  return null;
}

function parseArgs(argv) {
  const args = { check: false, pruneOrphans: false, report: null };
  for (let index = 0; index < argv.length; index += 1) {
    const arg = argv[index];
    if (arg === "--check") args.check = true;
    else if (arg === "--prune-orphans") args.pruneOrphans = true;
    else if (arg === "--report") {
      const value = argv[++index];
      if (!value) throw new Error("--report needs a path");
      args.report = value;
    } else if (arg === "--help" || arg === "-h") return { help: true };
    else throw new Error(`unknown argument: ${arg}`);
  }
  return args;
}

export function main(argv = process.argv.slice(2)) {
  const args = parseArgs(argv);
  if (args.help) {
    console.log(
      "用法：node adlo/scripts/skills-worktrees-sync.mjs [--check] [--prune-orphans] [--report <path>]",
    );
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
  const reportPath = buildReport(plan, { report: args.report });
  console.log(
    `[skills-worktrees] 工作树 ${worktrees.length} 棵；技能 ${plan.totalSkills} 个；已对齐 ${plan.aligned.length} 个`,
  );
  for (const conflict of plan.conflicts) {
    const reasonText =
      conflict.reason === "dirty-worktree"
        ? "工作区未提交（先提交并合并对齐）"
        : "同刻修改且内容不同，未自动覆盖";
    console.error(
      `[skills-worktrees] 冲突 ${conflict.name}：${conflict.worktrees
        .map((item) => item.branch ?? item.worktree)
        .join(" / ")}（${reasonText}）`,
    );
  }
  for (const item of plan.skipped) {
    if (item.reason !== "linked") {
      console.log(`[skills-worktrees] 跳过 ${item.name}（${item.reason}）`);
    }
  }
  for (const item of plan.orphans) {
    console.log(
      `[skills-worktrees] 未跟踪/退役技能目录 ${item.name} → ${item.worktree.branch ?? item.worktree.path}:${item.tree}（默认保留）`,
    );
  }

  const pending = plan.plans;
  if (pending.length === 0 && plan.orphans.length === 0) {
    console.log("[skills-worktrees] 全部一致，无需写入");
    if (reportPath) console.log(`[skills-worktrees] 报告 ${reportPath}`);
    return plan.conflicts.length ? 1 : 0;
  }
  if (args.check) {
    if (pending.length > 0) {
      console.error("[skills-worktrees] 以下副本需要对齐（--check 模式未写入）：");
      for (const item of pending) {
        console.error(
          `  ${item.name} → ${item.worktree.branch ?? item.worktree.path}:${item.tree} (${formatChangeCounts(item.plan)})`,
        );
        for (const change of item.plan.changes) {
          console.error(`    ${CHANGE_MARK[change.kind]} ${change.rel}`);
        }
      }
    }
    if (plan.orphans.length > 0) {
      console.error(
        "[skills-worktrees] 存在未跟踪/退役技能目录；同步时需显式加 --prune-orphans 才会备份后移除",
      );
    }
    if (reportPath) console.log(`[skills-worktrees] 报告 ${reportPath}`);
    return 1;
  }

  commitTreePlans(pending.map((item) => item.plan));
  for (const item of pending) {
    console.log(
      `[skills-worktrees] 同步 ${item.name} → ${item.worktree.branch ?? item.worktree.path}:${item.tree} (${formatChangeCounts(item.plan)})`,
    );
    printPlanFileChanges(item.plan);
  }
  let orphanExit = 0;
  if (plan.orphans.length > 0) {
    if (args.pruneOrphans) {
      const backups = backupOrphanDirs(plan.orphans);
      for (const item of backups) {
        fs.rmSync(item.dir, { recursive: true, force: true });
        console.log(
          `[skills-worktrees] 移除退役残留 ${item.name} → ${item.worktree.branch ?? item.worktree.path}:${item.tree}（备份 ${item.backup}）`,
        );
      }
    } else {
      console.error(
        "[skills-worktrees] 未跟踪/退役技能目录保留未删；确认后用 --prune-orphans 备份并移除",
      );
      orphanExit = 1;
    }
  }
  if (reportPath) console.log(`[skills-worktrees] 报告 ${reportPath}`);
  return plan.conflicts.length || orphanExit ? 1 : 0;
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  try {
    process.exitCode = main(process.argv.slice(2));
  } catch (error) {
    console.error(`[skills-worktrees] 失败：${error.message}`);
    process.exitCode = 1;
  }
}
