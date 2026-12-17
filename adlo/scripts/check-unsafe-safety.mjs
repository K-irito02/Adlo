/**
 * 新增 `unsafe` 块的 SAFETY 注释门禁（只查本次变更）。
 *
 * 本仓规则要求每个 `unsafe` 块写明不变量（`project-engineering-constraints.md`），
 * 但 clippy 默认不检查；全仓已有历史 unsafe，直接开
 * `clippy::undocumented_unsafe_blocks` 会把存量债务一次性变成红门禁。这里与
 * `check-dead-code` 同一策略：只看本次 diff 新增的 `unsafe {`，要求同行或紧邻的
 * 注释块里有 `// SAFETY:`。
 *
 * 用法：`node adlo/scripts/check-unsafe-safety.mjs [--base <ref>]`
 */
import fs from "node:fs";
import path from "node:path";
import process from "node:process";
import { fileURLToPath } from "node:url";

import {
  changedFiles,
  createGit,
  parseAddedLines,
  resolveBase,
  resolveRepoRoot,
} from "./lib/git-scope.mjs";
import { isVendoredCratePath } from "./vendored-crates.mjs";

const here = path.dirname(fileURLToPath(import.meta.url));
const adloRoot = path.resolve(here, "..");

/** 去掉 Rust 注释但保持行数不变，避免注释里的 `unsafe {` 被误判。 */
export function stripRustComments(text) {
  return text
    .replace(/\/\*[\s\S]*?\*\//g, (block) => block.replace(/[^\n]/g, " "))
    .replace(/\/\/.*$/gm, "");
}

/** 返回 `unsafe {` 起始行号（1-based）。 */
export function findUnsafeStarts(text) {
  const lines = stripRustComments(text).split(/\r?\n/);
  const starts = [];
  lines.forEach((line, index) => {
    if (/\bunsafe\s*\{/.test(line)) starts.push(index + 1);
  });
  return starts;
}

/** 同行、紧邻注释块或隔空行/属性后的 `// SAFETY:` 都算已说明。 */
export function hasSafetyComment(text, lineNumber) {
  const lines = text.split(/\r?\n/);
  const index = lineNumber - 1;
  if (!lines[index]) return false;
  if (/\/\/\s*SAFETY:/.test(lines[index])) return true;

  let cursor = index - 1;
  while (cursor >= 0) {
    const line = lines[cursor];
    if (/^\s*$/.test(line) || /^\s*#\[/.test(line)) {
      cursor -= 1;
      continue;
    }
    if (/^\s*\/\//.test(line)) {
      if (/\/\/\s*SAFETY:/.test(line)) return true;
      cursor -= 1;
      continue;
    }
    break;
  }
  return false;
}

function parseBaseArg(argv) {
  let base = null;
  for (let index = 0; index < argv.length; index += 1) {
    const arg = argv[index];
    if (arg === "--base") {
      const value = argv[index + 1];
      if (!value || value.startsWith("--")) {
        throw new Error("--base needs a ref (e.g. --base HEAD)");
      }
      base = value;
      index += 1;
    } else if (arg.startsWith("--base=")) {
      base = arg.slice("--base=".length);
    } else {
      throw new Error(`unknown argument: ${arg}`);
    }
  }
  return base;
}

function main() {
  const repoRoot = resolveRepoRoot(adloRoot);
  if (!repoRoot) {
    console.error("[check-unsafe-safety] not inside a git repo");
    process.exit(1);
  }
  const git = createGit(repoRoot);
  const { base } = resolveBase(git, parseBaseArg(process.argv.slice(2)));
  const { files, untracked: untrackedList } = changedFiles(git, base);
  const untracked = new Set(untrackedList);
  const changedRustFiles = files.filter(
    (file) =>
      file.startsWith("adlo/") &&
      file.endsWith(".rs") &&
      // vendored crate 的上游 unsafe 块不能改写（否则无法逐字比对升级，见
      // vendored-crates.mjs）；补丁新增的 unsafe 仍按常规评审。
      !isVendoredCratePath(file),
  );
  const problems = [];
  for (const relative of changedRustFiles) {
    const absolute = path.join(repoRoot, relative);
    if (!fs.existsSync(absolute)) continue;
    const text = fs.readFileSync(absolute, "utf8");
    const added = untracked.has(relative)
      ? new Set(text.split(/\r?\n/).map((_, index) => index + 1))
      : new Set(
          parseAddedLines(git(["diff", "-U0", base, "--", relative], { optional: true }) ?? "").map(
            ({ line }) => line,
          ),
        );
    if (added.size === 0) continue;
    for (const line of findUnsafeStarts(text)) {
      if (added.has(line) && !hasSafetyComment(text, line)) {
        problems.push(`${relative}:${line} unsafe block missing // SAFETY: comment`);
      }
    }
  }

  if (problems.length > 0) {
    console.log(`[check-unsafe-safety] base=${base} ${problems.length} problem(s):`);
    for (const problem of problems) console.log(`  - ${problem}`);
    process.exit(1);
  }
  console.log(`[check-unsafe-safety] OK (base=${base})`);
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  main();
}
