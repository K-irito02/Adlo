#!/usr/bin/env node
/**
 * Rust `allow(dead_code)` 门禁：新增/修改的无条件 `#[allow(dead_code)]` /
 * `#![allow(dead_code)]`（或 `expect(dead_code)`）需要带 `dead-code-allow: <理由>`。
 *
 * 2026-12-30 retro：迁移期 WebView2 遗留代码被模块级 `allow(dead_code)` 掩盖，
 * R2 清理连续 3 轮才发现下载回调、浏览器 gate、插件激活表、CEF 包装与状态机。
 * 这里把“新增豁免需显式说明理由”机械化；条件编译的 `cfg_attr(..., allow(dead_code))`
 * 不在此列。
 *
 * 用法：`node scripts/check-rust-dead-code.mjs [--base <ref>]`
 * 范围：`adlo/` 下的 `.rs` 文件（排除 vendored crate）diff 新增行 + 未跟踪文件。
 */
import { existsSync, readFileSync } from "node:fs";
import path from "node:path";
import process from "node:process";
import { fileURLToPath } from "node:url";
import {
  changedFiles,
  createGit,
  parseAddedLines,
  parseBaseArg,
  resolveBase,
  resolveRepoRoot,
} from "./lib/git-scope.mjs";
import { isVendoredCratePath } from "./vendored-crates.mjs";

const implRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const ALLOW_MARKER = /dead-code-allow:\s*\S/;
const DEAD_CODE_ALLOW_RE = /\b(?:allow|expect)\s*\([^)]*\bdead_code\b[^)]*\)/;

export function isDeadCodeAllowScope(file) {
  const normalized = String(file).replace(/\\/g, "/");
  return (
    /^adlo\/.*\.rs$/.test(normalized) &&
    !isVendoredCratePath(normalized) &&
    !normalized.startsWith("adlo/frontend/")
  );
}

function isConditionalAttribute(line) {
  return /\bcfg_attr\s*\(/.test(line);
}

function markerOnLineOrAbove(currentLines, lineIndex) {
  if (ALLOW_MARKER.test(currentLines[lineIndex] ?? "")) return true;
  return ALLOW_MARKER.test(currentLines[lineIndex - 1] ?? "");
}

/** Return added-line findings; pure for tests. */
export function findDeadCodeAllows({ file, addedLines, currentLines }) {
  const findings = [];
  for (const added of addedLines) {
    const lineIndex = added.line - 1;
    if (lineIndex < 0 || lineIndex >= currentLines.length) continue;
    const line = currentLines[lineIndex];
    if (!DEAD_CODE_ALLOW_RE.test(line) || isConditionalAttribute(line)) continue;
    if (markerOnLineOrAbove(currentLines, lineIndex)) continue;
    findings.push({ file, line: added.line, text: line.trim() });
  }
  return findings;
}

export function checkDeadCodeAllows({ repoRoot, git, base }) {
  const { tracked, untracked } = changedFiles(git, base);
  const untrackedSet = new Set(untracked);
  const files = [...new Set([...tracked, ...untracked])]
    .filter(isDeadCodeAllowScope)
    .filter((file) => existsSync(path.join(repoRoot, file)));
  const findings = [];
  for (const file of files) {
    const currentLines = readFileSync(path.join(repoRoot, file), "utf8").split(/\r?\n/);
    const addedLines = untrackedSet.has(file)
      ? currentLines.map((text, index) => ({ line: index + 1, text }))
      : parseAddedLines(git(["diff", "-U0", "--no-color", base, "--", file]));
    findings.push(...findDeadCodeAllows({ file, addedLines, currentLines }));
  }
  return { files: files.length, findings };
}

function main() {
  const argv = process.argv.slice(2);
  if (argv.includes("--help") || argv.includes("-h")) {
    console.log("usage: node scripts/check-rust-dead-code.mjs [--base <ref>]");
    return;
  }
  let baseOverride;
  try {
    baseOverride = parseBaseArg(argv);
  } catch (error) {
    console.error(`[rust-dead-code] ${error.message}`);
    process.exit(1);
  }
  const repoRoot = resolveRepoRoot(implRoot);
  if (!repoRoot) {
    console.error("[rust-dead-code] not inside a git repo");
    process.exit(1);
  }
  const git = createGit(repoRoot);
  const { base } = resolveBase(git, baseOverride);
  const { files, findings } = checkDeadCodeAllows({ repoRoot, git, base });
  if (findings.length > 0) {
    console.error(
      `[rust-dead-code] base=${base} ${findings.length} unconditioned dead_code allow(s) need a reason:`,
    );
    for (const finding of findings) {
      console.error(`  - ${finding.file}:${finding.line} ${finding.text}`);
    }
    console.error(
      "[rust-dead-code] 删掉失效代码，或在同一行/上一行加 `// dead-code-allow: <理由>`；条件编译请用 `#[cfg_attr(..., allow(dead_code))]`。",
    );
    process.exit(1);
  }
  console.log(`[rust-dead-code] OK (base=${base}, ${files} file(s))`);
}

const isMain =
  Boolean(process.argv[1]) &&
  path.resolve(process.argv[1]).toLowerCase() === fileURLToPath(import.meta.url).toLowerCase();

if (isMain) {
  main();
}
