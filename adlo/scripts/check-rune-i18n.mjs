#!/usr/bin/env node
/**
 * Rune i18n 静态门禁：新增/修改的 Rune UI 渲染行里，非字符串字面量的 `text(...)`
 * 会整串经过词典翻译，可能篡改路径、URL、错误等动态数据。
 *
 * 2026-12-30 retro：R1 rev2–rev7 连续 6 轮都在修 `text()` 与 `raw_text()` 混用。
 * 这里把判定前移到提交阶段：动态数据用 `raw_text` + `i18n::tr*` 前缀；确需把静态
 * 模板（如仅含计数）交给 `text` 时，在调用行或紧邻上一行加 `i18n-allow: <理由>`。
 *
 * 用法：`node scripts/check-rune-i18n.mjs [--base <ref>]`
 * 范围：`adlo/rune-app/src/` 下的 `.rs` 文件 diff 新增行 + 未跟踪文件。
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

const implRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const ALLOW_MARKER = /i18n-allow:\s*\S/;

export function isRuneI18nScope(file) {
  const normalized = String(file).replace(/\\/g, "/");
  return /^adlo\/rune-app\/src\/.*\.rs$/.test(normalized);
}

function findClosingParen(currentLines, startLineIndex, startOffset) {
  let depth = 1;
  let inString = false;
  let escaped = false;
  for (let lineIndex = startLineIndex; lineIndex < currentLines.length; lineIndex += 1) {
    const line = currentLines[lineIndex];
    const begin = lineIndex === startLineIndex ? startOffset : 0;
    for (let index = begin; index < line.length; index += 1) {
      const ch = line[index];
      if (inString) {
        if (escaped) {
          escaped = false;
        } else if (ch === "\\") {
          escaped = true;
        } else if (ch === '"') {
          inString = false;
        }
        continue;
      }
      if (ch === '"') {
        inString = true;
        continue;
      }
      if (ch === "/" && line[index + 1] === "/") {
        break;
      }
      if (ch === "(") {
        depth += 1;
      } else if (ch === ")") {
        depth -= 1;
        if (depth === 0) {
          return { lineIndex, endIndex: index };
        }
      }
    }
  }
  return null;
}

function lineHasAllowMarker(line) {
  return ALLOW_MARKER.test(line ?? "");
}

function isStringLiteral(argument) {
  return /^\s*r?#*"/.test(argument);
}

/**
 * Find dynamic `text(...)` calls in added lines (1-based current line numbers).
 * `raw_text(...)`, `rune::text(...)`, method calls and `fn text(...)` are ignored.
 */
export function findRuneI18nFindings({ file, addedLines, currentLines }) {
  const findings = [];
  const seen = new Set();
  for (const added of addedLines) {
    const lineIndex = added.line - 1;
    if (lineIndex < 0 || lineIndex >= currentLines.length) continue;
    const line = currentLines[lineIndex];
    const trimmed = line.trim();
    if (trimmed.startsWith("//") || trimmed.startsWith("/*") || trimmed.startsWith("*")) {
      continue;
    }
    const callPattern = /(?<![A-Za-z0-9_:.])text\(/g;
    for (const match of line.matchAll(callPattern)) {
      if (match.index === undefined || /\bfn\s+$/.test(line.slice(0, match.index))) {
        continue;
      }
      if (seen.has(lineIndex)) continue;
      const close = findClosingParen(currentLines, lineIndex, match.index + "text(".length);
      if (!close) continue;
      const spanLines = currentLines.slice(lineIndex, close.lineIndex + 1);
      const markerPresent =
        lineHasAllowMarker(spanLines[0]) ||
        lineHasAllowMarker(currentLines[lineIndex - 1]) ||
        spanLines.slice(1).some(lineHasAllowMarker);
      if (markerPresent) continue;
      const startIndex = match.index + "text(".length;
      let argument;
      if (close.lineIndex === lineIndex) {
        argument = line.slice(startIndex, close.endIndex);
      } else {
        const parts = [line.slice(startIndex)];
        for (let index = lineIndex + 1; index < close.lineIndex; index += 1) {
          parts.push(currentLines[index]);
        }
        parts.push(currentLines[close.lineIndex].slice(0, close.endIndex));
        argument = parts.join("\n");
      }
      if (isStringLiteral(argument)) continue;
      seen.add(lineIndex);
      findings.push({
        file,
        line: added.line,
        call: line.trim().slice(0, 120),
      });
    }
  }
  return findings;
}

export function checkRuneI18n({ repoRoot, git, base }) {
  const { tracked, untracked } = changedFiles(git, base);
  const untrackedSet = new Set(untracked);
  const files = [...new Set([...tracked, ...untracked])]
    .filter(isRuneI18nScope)
    .filter((file) => existsSync(path.join(repoRoot, file)));
  const findings = [];
  for (const file of files) {
    const currentLines = readFileSync(path.join(repoRoot, file), "utf8").split(/\r?\n/);
    const addedLines = untrackedSet.has(file)
      ? currentLines.map((text, index) => ({ line: index + 1, text }))
      : parseAddedLines(git(["diff", "-U0", "--no-color", base, "--", file]));
    findings.push(...findRuneI18nFindings({ file, addedLines, currentLines }));
  }
  return { files: files.length, findings };
}

function main() {
  const argv = process.argv.slice(2);
  if (argv.includes("--help") || argv.includes("-h")) {
    console.log("usage: node scripts/check-rune-i18n.mjs [--base <ref>]");
    return;
  }
  let baseOverride;
  try {
    baseOverride = parseBaseArg(argv);
  } catch (error) {
    console.error(`[rune-i18n] ${error.message}`);
    process.exit(1);
  }
  const repoRoot = resolveRepoRoot(implRoot);
  if (!repoRoot) {
    console.error("[rune-i18n] not inside a git repo");
    process.exit(1);
  }
  const git = createGit(repoRoot);
  const { base } = resolveBase(git, baseOverride);
  const { files, findings } = checkRuneI18n({ repoRoot, git, base });
  if (findings.length > 0) {
    console.error(
      `[rune-i18n] base=${base} ${findings.length} dynamic text() call(s) must use raw_text + i18n prefix:`,
    );
    for (const finding of findings) {
      console.error(`  - ${finding.file}:${finding.line} ${finding.call}`);
    }
    console.error(
      '[rune-i18n] 动态数据/错误/路径用 raw_text(format!("{}...", i18n::tr("..."))); 纯静态模板加 `// i18n-allow: <理由>`。',
    );
    process.exit(1);
  }
  console.log(`[rune-i18n] OK (base=${base}, ${files} file(s))`);
}

const isMain =
  Boolean(process.argv[1]) &&
  path.resolve(process.argv[1]).toLowerCase() === fileURLToPath(import.meta.url).toLowerCase();

if (isMain) {
  main();
}
