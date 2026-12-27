#!/usr/bin/env node
/**
 * 本地规划文档跨工作树同步。
 *
 * `docs/roadmap/`、`docs/maoxiong-vpn/`、`references/ghostty/` 等本地文件**不入库**，但本仓用
 * 多工作树并行开发：每个工作树各存一份就会分叉（曾出现 slot-1 有、main 与
 * slot-2 没有的情况）。本脚本把各工作树的副本对齐：
 *
 * - 同步源 = **最近修改**的那份副本（谁改的谁说了算）；
 * - 两份副本 mtime 相同但内容不同 = 冲突，拒绝自动覆盖，打印差异让人裁决；
 * - 文件只在部分工作树存在时，复制到其余工作树。
 *
 * 用法：
 *   node adlo/scripts/local-docs-sync.mjs            # 对齐（写入缺失/落后的副本）
 *   node adlo/scripts/local-docs-sync.mjs --check    # 只报告分叉，分叉时退出码 1
 *   node adlo/scripts/local-docs-sync.mjs --dir docs/roadmap --dir docs/notes
 */
import fs from "node:fs";
import path from "node:path";
import process from "node:process";
import { execFileSync } from "node:child_process";
import { fileURLToPath } from "node:url";

const scriptDir = path.dirname(fileURLToPath(import.meta.url));
const repoRoot = path.resolve(scriptDir, "../..");

/** 需要跨工作树保持一致的本地目录（相对仓库根）。 */
export const DEFAULT_SHARED_DIRS = ["docs/roadmap", "docs/maoxiong-vpn", "references/ghostty"];

/** mtime 相同（±1s）且内容不同 → 冲突。 */
const MTIME_TOLERANCE_MS = 1000;

/** 解析 `git worktree list --porcelain`。 */
export function parseWorktrees(porcelain) {
  const worktrees = [];
  let current = null;
  for (const line of porcelain.split("\n")) {
    if (line.startsWith("worktree ")) {
      current = { path: line.slice("worktree ".length).trim(), branch: null };
      worktrees.push(current);
    } else if (line.startsWith("branch ") && current) {
      current.branch = line
        .slice("branch ".length)
        .trim()
        .replace(/^refs\/heads\//, "");
    }
  }
  return worktrees;
}

/** 列出目录下的相对文件路径（只取文件，不递归符号链接）。 */
export function listFiles(root) {
  if (!fs.existsSync(root)) return [];
  const files = [];
  const walk = (dir, prefix) => {
    for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
      const rel = prefix ? `${prefix}/${entry.name}` : entry.name;
      const full = path.join(dir, entry.name);
      if (entry.isDirectory()) walk(full, rel);
      else if (entry.isFile()) files.push(rel);
    }
  };
  walk(root, "");
  return files.sort();
}

/**
 * 收集每个共享文件在各工作树的副本。
 * 返回 Map<相对路径（含目录前缀）, Array<{worktree, abs, bytes, mtimeMs}>>。
 */
export function collectCopies(worktrees, sharedDirs) {
  const copies = new Map();
  for (const worktree of worktrees) {
    for (const dir of sharedDirs) {
      const root = path.join(worktree.path, dir);
      for (const rel of listFiles(root)) {
        const abs = path.join(root, rel);
        const stat = fs.statSync(abs);
        const key = `${dir}/${rel}`;
        if (!copies.has(key)) copies.set(key, []);
        copies.get(key).push({
          worktree: worktree.path,
          branch: worktree.branch,
          abs,
          bytes: fs.readFileSync(abs),
          mtimeMs: stat.mtimeMs,
        });
      }
    }
  }
  return copies;
}

/**
 * 为每个文件算出同步方案。
 * 返回 { aligned, conflicts, actions }：
 * - aligned：所有副本内容一致；
 * - conflicts：mtime 相同但内容不同，需人工裁决；
 * - actions：需要写入的目标 {target, source, reason}。
 */
export function planSync(copies) {
  const aligned = [];
  const conflicts = [];
  const actions = [];

  for (const [key, list] of [...copies.entries()].sort((a, b) => a[0].localeCompare(b[0]))) {
    if (list.length <= 1) {
      if (list.length === 1) {
        const only = list[0];
        actions.push({
          key,
          target: null,
          source: only.abs,
          reason: "missing-copy",
          worktrees: [],
        });
      }
      continue;
    }
    const first = list[0].bytes;
    const same = list.every((c) => c.bytes.equals(first));
    if (same) {
      aligned.push(key);
      continue;
    }
    const newest = Math.max(...list.map((c) => c.mtimeMs));
    const winners = list.filter((c) => newest - c.mtimeMs <= MTIME_TOLERANCE_MS);
    const winnerBytes = winners[0].bytes;
    const winnerConflict = winners.some((c) => !c.bytes.equals(winnerBytes));
    if (winnerConflict) {
      conflicts.push({
        key,
        worktrees: winners.map((c) => ({ worktree: c.worktree, branch: c.branch })),
      });
      continue;
    }
    const source = winners[0];
    for (const copy of list) {
      if (copy === source) continue;
      actions.push({
        key,
        target: copy.abs,
        source: source.abs,
        reason: newest - copy.mtimeMs <= MTIME_TOLERANCE_MS ? "content-differs" : "stale",
        worktrees: [{ worktree: copy.worktree, branch: copy.branch }],
      });
    }
  }
  return { aligned, conflicts, actions };
}

function parseArgs(argv) {
  const dirs = [];
  let check = false;
  for (let i = 0; i < argv.length; i += 1) {
    const arg = argv[i];
    if (arg === "--check") check = true;
    else if (arg === "--dir") dirs.push(argv[++i]);
    else if (arg === "--help" || arg === "-h") return { help: true };
    else throw new Error(`未知参数：${arg}`);
  }
  return { check, dirs: dirs.length ? dirs : DEFAULT_SHARED_DIRS };
}

export function main(argv) {
  const args = parseArgs(argv);
  if (args.help) {
    console.log("用法：node adlo/scripts/local-docs-sync.mjs [--check] [--dir <相对目录>]");
    return 0;
  }
  const porcelain = execFileSync("git", ["worktree", "list", "--porcelain"], {
    cwd: repoRoot,
    encoding: "utf8",
  });
  const worktrees = parseWorktrees(porcelain);
  if (worktrees.length <= 1) {
    console.log(`[local-docs] 只有 ${worktrees.length} 棵工作树，跳过同步`);
    return 0;
  }
  const copies = collectCopies(worktrees, args.dirs);
  if (copies.size === 0) {
    console.log(`[local-docs] ${args.dirs.join("、")} 下没有文件，跳过`);
    return 0;
  }
  const { aligned, conflicts, actions } = planSync(copies);
  console.log(
    `[local-docs] 工作树 ${worktrees.length} 棵；文件 ${copies.size} 个；已对齐 ${aligned.length} 个`,
  );

  if (conflicts.length) {
    console.error("[local-docs] 冲突（同一时间被改、内容不同，未自动覆盖）：");
    for (const c of conflicts) {
      console.error(
        `  ${c.key}：${c.worktrees.map((w) => `${w.branch ?? w.worktree}`).join(" / ")}`,
      );
    }
  }

  const pending = actions.filter((a) => a.target !== null);
  const missing = actions.filter((a) => a.target === null);
  if (pending.length === 0 && missing.length === 0) {
    console.log("[local-docs] 全部一致，无需写入");
    return conflicts.length ? 1 : 0;
  }
  if (args.check) {
    console.error("[local-docs] 以下副本需要同步（--check 模式未写入）：");
    for (const a of pending)
      console.error(`  ${a.key} → ${a.target}（来源 ${a.source}，${a.reason}）`);
    for (const a of missing) {
      console.error(`  ${a.key} 仅存在于 ${a.source}，其余工作树缺失`);
    }
    return 1;
  }
  for (const a of pending) {
    fs.mkdirSync(path.dirname(a.target), { recursive: true });
    fs.copyFileSync(a.source, a.target);
    console.log(`[local-docs] 同步 ${a.key} → ${a.target}（${a.reason}）`);
  }
  for (const a of missing) {
    for (const worktree of worktrees) {
      const target = path.join(worktree.path, a.key);
      if (fs.existsSync(target)) continue;
      fs.mkdirSync(path.dirname(target), { recursive: true });
      fs.copyFileSync(a.source, target);
      console.log(`[local-docs] 补齐 ${a.key} → ${target}`);
    }
  }
  return conflicts.length ? 1 : 0;
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  try {
    process.exitCode = main(process.argv.slice(2));
  } catch (error) {
    console.error(`[local-docs] 失败：${error.message}`);
    process.exitCode = 1;
  }
}
