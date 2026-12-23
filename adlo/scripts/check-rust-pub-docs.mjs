#!/usr/bin/env node
/**
 * 变更感知的 Rust `pub` 文档门禁：本次新增的公开条目需带 `///` 文档。
 *
 * 为什么：P4 R1 曾多轮发现新增 `pub fn` / `pub enum` 缺少领域或消费方说明，
 * 这类问题在 clippy 中不报、只能等审查子代理发现后返工。这里把同一判据在
 * 编辑/提交阶段机械拦下：只查改动文件的新增行（base 中已有的历史债不追溯）。
 *
 * 用法：`node scripts/check-rust-pub-docs.mjs [--base <ref>]`
 * 覆盖范围：`adlo/crates/<crate>/src` 下的 `.rs` 与 `adlo/src-tauri/src` 下的 `.rs`。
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
const SCRIPT_PATH = fileURLToPath(import.meta.url);

const PUB_ITEM_RE =
  /^(\s*)pub(?:\(([^)]*)\))?\s+(?:(?:async|unsafe)\s+)*(?:(?:extern\s+"[^"]*"\s+)?(?:const\s+fn|fn|struct|enum|trait|type|const|static|mod|union))\s+([A-Za-z_][A-Za-z0-9_]*)/;

export function isScopedRustSource(file) {
  const normalized = String(file).replace(/\\/g, "/");
  return /^adlo\/(?:crates\/[^/]+\/src|src-tauri\/src)\/.*\.rs$/.test(normalized);
}

function attributeStartIndex(lines, endIndex) {
  for (let index = endIndex; index >= Math.max(0, endIndex - 20); index -= 1) {
    const trimmed = lines[index].trim();
    if (!trimmed || trimmed.startsWith("//")) return null;
    if (trimmed.startsWith("#[")) {
      const segment = lines.slice(index, endIndex + 1).join("\n");
      const opens = (segment.match(/\[/g) ?? []).length;
      const closes = (segment.match(/\]/g) ?? []).length;
      return opens > 0 && opens === closes ? index : null;
    }
    if (
      !trimmed.startsWith("#[") &&
      (trimmed.includes("{") || trimmed.includes("}") || trimmed.endsWith(";"))
    ) {
      return null;
    }
  }
  return null;
}

/** Whether the item at `lineIndex` has a non-empty `///` doc (attrs may sit between). */
export function hasDocAbove(lines, lineIndex) {
  let index = lineIndex - 1;
  let foundDoc = false;
  for (let visited = 0; index >= 0 && visited < 40; visited += 1) {
    const trimmed = lines[index].trim();
    if (trimmed.startsWith("///")) {
      if (trimmed.slice(3).replace(/^\/+/, "").trim().length > 0) foundDoc = true;
      index -= 1;
      continue;
    }
    if (trimmed === "" || trimmed.startsWith("//")) return foundDoc;
    if (trimmed.startsWith("#[")) {
      if (/^#\[\s*doc\b/.test(trimmed) && /=\s*"[^"]+"/.test(trimmed)) foundDoc = true;
      index -= 1;
      continue;
    }
    const start = attributeStartIndex(lines, index);
    if (start !== null) {
      index = start - 1;
      continue;
    }
    return foundDoc;
  }
  return foundDoc;
}

/**
 * Find newly added `pub` items missing a `///` doc comment.
 * `addedLines` has `{ line, text }` with 1-based current line numbers.
 */
export function findUndocumentedPubs({ file, addedLines, currentLines }) {
  const findings = [];
  const seen = new Set();
  for (const added of addedLines) {
    const match = PUB_ITEM_RE.exec(added.text);
    if (!match) continue;
    const lineIndex = added.line - 1;
    if (lineIndex < 0 || lineIndex >= currentLines.length) continue;
    if (!PUB_ITEM_RE.test(currentLines[lineIndex])) continue;
    if (hasDocAbove(currentLines, lineIndex)) continue;
    if (seen.has(lineIndex)) continue;
    seen.add(lineIndex);
    findings.push({
      file,
      line: added.line,
      name: match[3],
      visibility: match[2] === undefined ? "pub" : `pub(${match[2]})`,
      text: added.text.trim(),
    });
  }
  return findings;
}

export function checkRustPubDocs({ repoRoot, git, base }) {
  const { tracked, untracked } = changedFiles(git, base);
  const untrackedSet = new Set(untracked);
  const rustFiles = [...new Set([...tracked, ...untracked])]
    .filter(isScopedRustSource)
    .filter((file) => existsSync(path.join(repoRoot, file)));
  const findings = [];
  for (const file of rustFiles) {
    const currentText = readFileSync(path.join(repoRoot, file), "utf8");
    const currentLines = currentText.split(/\r?\n/);
    let addedLines;
    if (untrackedSet.has(file)) {
      addedLines = currentLines.map((text, index) => ({ line: index + 1, text }));
    } else {
      const diff = git(["diff", "-U0", "--no-color", base, "--", file]);
      addedLines = parseAddedLines(diff);
    }
    findings.push(...findUndocumentedPubs({ file, addedLines, currentLines }));
  }
  return { files: rustFiles.length, findings };
}

function main() {
  const argv = process.argv.slice(2);
  if (argv.includes("--help") || argv.includes("-h")) {
    console.log("usage: node scripts/check-rust-pub-docs.mjs [--base <ref>]");
    return;
  }
  let baseOverride;
  try {
    baseOverride = parseBaseArg(argv);
  } catch (error) {
    console.error(`[check-rust-pub-docs] ${error.message}`);
    process.exit(1);
  }
  const repoRoot = resolveRepoRoot(implRoot);
  if (!repoRoot) {
    console.error("[check-rust-pub-docs] not inside a git repo");
    process.exit(1);
  }
  const git = createGit(repoRoot);
  const { base } = resolveBase(git, baseOverride);
  const { files, findings } = checkRustPubDocs({ repoRoot, git, base });
  if (findings.length > 0) {
    console.error(
      `[check-rust-pub-docs] base=${base} ${findings.length} undocumented new pub item(s):`,
    );
    for (const finding of findings) {
      console.error(
        `  - ${finding.file}:${finding.line} ${finding.visibility} ${finding.name} — add a /// doc comment describing its domain/consumer`,
      );
    }
    process.exit(1);
  }
  console.log(`[check-rust-pub-docs] OK (base=${base}, changed-rust-files=${files})`);
}

const isMain =
  Boolean(process.argv[1]) &&
  path.resolve(process.argv[1]).toLowerCase() === SCRIPT_PATH.toLowerCase();
if (isMain) {
  main();
}
