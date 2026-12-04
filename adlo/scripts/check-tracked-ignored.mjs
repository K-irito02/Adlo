#!/usr/bin/env node
/**
 * 已跟踪 ∩ 已忽略 冲突守卫。
 *
 * 动机（2026-12-04 retro）：`git rm --cached <dir>` + `.gitignore` 是本仓「把目录移出
 * 仓库、文件留在本机」的标准做法。但 `.gitignore` **对已跟踪文件无效**，而当时的自检
 * 只看 `git check-ignore -v`（只证明规则命中，不证明文件未跟踪）与一次瞬时的
 * `git status`（`D` 暂存可以被后续 `git stash`/`add -A` 抹掉）。结果两次提交都「成功」，
 * 文件仍在 `HEAD` 的树里。
 *
 * 可靠判定是 `git ls-files -ci --exclude-standard`：列出「已跟踪且被忽略」的文件。
 * 非空即说明某次 `git rm --cached` 没落地。
 *
 * 用法：`node scripts/check-tracked-ignored.mjs`（已挂 pre-commit 与 check:repo）
 */
import { spawnSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const here = path.dirname(fileURLToPath(import.meta.url));

/** 从 cwd 向上找 `.git`（链接工作树里是文件），不依赖可能被 hook 改写的 GIT_DIR。 */
export function findRepoRoot(start) {
  let dir = path.resolve(start);
  for (;;) {
    if (fs.existsSync(path.join(dir, ".git"))) {
      return dir;
    }
    const parent = path.dirname(dir);
    if (parent === dir) {
      return null;
    }
    dir = parent;
  }
}

/**
 * 返回「已跟踪且被忽略」的路径列表。纯函数式外壳：注入 git runner 便于单测。
 *
 * `runner(args)` 需返回 stdout 字符串。
 */
export function trackedButIgnored(runner) {
  const stdout = runner(["ls-files", "-ci", "--exclude-standard"]);
  return stdout
    .split(/\r?\n/)
    .map((line) => line.trim())
    .filter(Boolean);
}

export function defaultRunner(repoRoot) {
  return (args) => {
    const result = spawnSync("git", ["-C", repoRoot, ...args], { encoding: "utf8" });
    if (result.status !== 0) {
      throw new Error(`git ${args.join(" ")} failed: ${result.stderr ?? ""}`);
    }
    return (result.stdout ?? "").toString();
  };
}

export function main(repoRoot = findRepoRoot(process.cwd())) {
  if (!repoRoot) {
    console.error("[tracked-ignored] not inside a git repo");
    process.exit(1);
  }

  const files = trackedButIgnored(defaultRunner(repoRoot));
  if (files.length === 0) {
    console.log("[tracked-ignored] OK (no tracked file matches .gitignore)");
    return;
  }

  console.error(`[tracked-ignored] ${files.length} file(s) are tracked AND ignored:`);
  for (const file of files) {
    console.error(`  ${file}`);
  }
  console.error(
    "[tracked-ignored] `.gitignore` does not affect tracked files. Stop tracking them with:\n" +
      "  git rm -r --cached <dir-or-file>\n" +
      "then commit the removal (the files stay on disk).",
  );
  process.exit(1);
}

const isMain =
  Boolean(process.argv[1]) &&
  path.resolve(process.argv[1]) === path.resolve(fileURLToPath(import.meta.url));
if (isMain) {
  main();
}
