#!/usr/bin/env node
/**
 * 文档源码路径守卫：当前架构 / 源码地图文档里反引号引用的源码路径应当存在。
 *
 * 动机：`diff-viewer.md` 与 `terminal.md` 曾在模块搬家后继续指向已删除的
 * `regions/right-panel/diffCost.ts` / `flushScheduledBatch`，只有人工审查能发现
 * （2026-12-15 retro）。链接检查（check-docs-links）只看 README 的 Markdown 链接，
 * 不覆盖反引号里的源码路径。
 *
 * 范围：
 * - 无参数：全量扫描「描述当前实现」的 `docs/architecture/**`（排除 review 归档）与 `.agents/rules/codebase-map.md`。
 * - `--base <ref>`（check:changed / pre-commit 传变更基线）：除上述全量范围外，对
 *   `docs/analysis/{adlo,workspace}/**` 与 `docs/operations/ui-manual/**` 只检查本次新增/修改的行，
 *   避免追讨既有历史路径债务，同时拦住新引入的已删路径/符号。
 * 历史轮次（`docs/root-cause-to-close/**`、`docs/superpowers/**`）、`docs/architecture/reviews/**`
 * 与 `docs/architecture/deepening/**`（进度/审查归档）不在扫描内。
 *
 * 用法：node scripts/check-doc-source-paths.mjs [--base <ref>]
 * 豁免：行尾或文件内写 `doc-path-allow: <理由>`。
 */
import { existsSync, readFileSync, readdirSync } from "node:fs";
import path from "node:path";
import process from "node:process";
import { fileURLToPath } from "node:url";
import {
  changedFiles,
  createGit,
  parseAddedLines,
  parseBaseArg,
  resolveBase,
} from "./lib/git-scope.mjs";

const here = path.dirname(fileURLToPath(import.meta.url));
const repoRoot = path.resolve(here, "../..");
const SCAN_DIRS = ["docs/architecture"];
const SCAN_FILES = [".agents/rules/codebase-map.md"];
// 这些文档保留既有历史路径债；--base 模式下只检查本次新增/修改的行。
const CHANGED_ONLY_DIRS = [
  "docs/analysis/adlo",
  "docs/analysis/workspace",
  "docs/operations/ui-manual",
];
const SOURCE_EXT = /\.(?:ts|tsx|js|jsx|mjs|cjs|rs|css|md|json)$/;
const ALLOW_MARKER = "doc-path-allow";

/** 跳过明显不是仓库内源码路径的代码块。 */
function isCandidate(raw) {
  if (!raw.includes("/") || !SOURCE_EXT.test(normalize(raw))) return false;
  if (/[*?<>{}]|\.\.\.|\s/.test(raw)) return false;
  if (/^(?:https?:|mailto:|~|\$|[A-Za-z]:[\\/]|\/)/i.test(raw)) return false;
  if (raw.startsWith("references/") || raw.startsWith("node_modules/")) return false;
  return true;
}

/** 去掉 `:12` / `:12-34`、`#fragment` 等定位后缀，保留仓库路径。 */
function normalize(raw) {
  const withoutFragment = raw.replace(/#.*$/, "");
  const colon = withoutFragment.search(/:\d/);
  return (colon === -1 ? withoutFragment : withoutFragment.slice(0, colon)).replace(/^\.\//, "");
}

/** 当前仓库内是否存在这个路径；兼容文档里省略 `adlo/` 或 `frontend/` 前缀。 */
export function resolvesInRepo(rel, exists = existsSync) {
  if (path.isAbsolute(rel)) return false;
  const candidates = [
    rel,
    `adlo/${rel}`,
    `adlo/frontend/${rel}`,
    `adlo/frontend/src/${rel}`,
    `adlo/frontend/src/app/${rel}`,
    `adlo/frontend/src/app/features/${rel}`,
    `adlo/frontend/src/styles/${rel}`,
    rel.startsWith("frontend/") ? `adlo/${rel}` : null,
    rel.startsWith("adlo/") ? rel.slice("adlo/".length) : null,
  ].filter(Boolean);
  return candidates.some((candidate) =>
    exists(path.join(repoRoot, candidate).split(path.sep).join("/")),
  );
}

/** 抽取一段 Markdown 里的源码路径候选（行号从 1 开始）。 */
export function extractDocSourcePaths(text) {
  const found = [];
  text.split(/\r?\n/).forEach((line, index) => {
    if (line.includes(ALLOW_MARKER)) return;
    for (const match of line.matchAll(/`([^`\n]+)`/g)) {
      const raw = match[1].trim();
      if (!isCandidate(raw)) continue;
      found.push({ line: index + 1, path: normalize(raw), raw });
    }
  });
  return found;
}

const SYMBOL_REF = /^([A-Za-z_$][\w$]*)\.([A-Za-z_$][\w$]*)$/;
/** 文档里的浏览器 / 宿主全局对象：同名源文件存在也不代表成员应出现在仓库源码。 */
const GLOBAL_MODULES = new Set([
  "window",
  "document",
  "navigator",
  "console",
  "performance",
  "result",
  "buffer",
  "process",
  "localStorage",
  "sessionStorage",
  "fetch",
]);
const SOURCE_ROOTS = ["adlo/rune-app/src", "adlo/crates", "adlo/browser-engine/src"];

function collectSourceFiles(dir, out) {
  for (const entry of readdirSync(path.join(repoRoot, dir), { withFileTypes: true })) {
    const rel = `${dir}/${entry.name}`;
    if (entry.isDirectory()) collectSourceFiles(rel, out);
    else out.push(rel);
  }
  return out;
}

let sourceIndex = null;
const sourceTextCache = new Map();

function readSourceText(rel) {
  if (!sourceTextCache.has(rel)) {
    sourceTextCache.set(rel, readFileSync(path.join(repoRoot, rel), "utf8"));
  }
  return sourceTextCache.get(rel);
}

/** 源码路径符号（`module.member`）只在该 module 文件存在时校验 member 出现。 */
function sourceFilesByName() {
  if (sourceIndex) return sourceIndex;
  sourceIndex = new Map();
  for (const root of SOURCE_ROOTS) {
    if (!existsSync(path.join(repoRoot, root))) continue;
    for (const rel of collectSourceFiles(root, [])) {
      const base = path.basename(rel).replace(/\.(?:ts|tsx|js|jsx|mjs|rs)$/, "");
      if (!sourceIndex.has(base)) sourceIndex.set(base, []);
      sourceIndex.get(base).push(rel);
    }
  }
  return sourceIndex;
}

/** 抽取反引号里的 `module.member` 符号候选。 */
export function extractDocSymbolRefs(text) {
  const found = [];
  text.split(/\r?\n/).forEach((line, index) => {
    if (line.includes(ALLOW_MARKER)) return;
    for (const match of line.matchAll(/`([^`\n]+)`/g)) {
      const raw = match[1].trim();
      if (SOURCE_EXT.test(normalize(raw))) continue;
      const matchSymbol = SYMBOL_REF.exec(raw);
      if (!matchSymbol) continue;
      const [, module, member] = matchSymbol;
      const isConstant = /^[A-Z][A-Z0-9_]*$/.test(member);
      if (
        GLOBAL_MODULES.has(module) ||
        member.startsWith("_") ||
        (member.includes("_") && !isConstant)
      ) {
        continue;
      }
      found.push({ line: index + 1, module, member, raw });
    }
  });
  return found;
}

/** member 是否在任一同名 module 文件里出现（整词匹配）。 */
export function resolvesSymbolInRepo(ref, filesByName = sourceFilesByName()) {
  const files = filesByName.get(ref.module);
  if (!files || files.length === 0) {
    // 同名 module 不在仓库：可能是外部 API / 历史符号，路径检查不负责猜测。
    return true;
  }
  const word = new RegExp(`\\b${ref.member}\\b`);
  if (files.some((rel) => word.test(readSourceText(rel)))) {
    return true;
  }
  // 全小写标识符常是局部接收者变量（如 `engine.resize`），可能撞上无关同名文件；
  // 此时只要成员在任一同类源码里真实存在就放行，避免把合法实例方法误报成已删成员。
  if (/^[a-z][a-z0-9]*$/.test(ref.module)) {
    return [...filesByName.values()].flat().some((rel) => word.test(readSourceText(rel)));
  }
  return false;
}

/** 返回不存在于仓库的路径 / 符号引用。`exists` 可注入用于测试。 */
export function findStaleDocPaths(
  text,
  file,
  exists = existsSync,
  filesByName = sourceFilesByName(),
) {
  const stale = extractDocSourcePaths(text)
    .filter((entry) => !resolvesInRepo(entry.path, exists))
    .map((entry) => ({ file, line: entry.line, path: entry.path, raw: entry.raw, kind: "path" }));
  const symbols = extractDocSymbolRefs(text)
    .filter((entry) => !resolvesSymbolInRepo(entry, filesByName))
    .map((entry) => ({
      file,
      line: entry.line,
      path: `${entry.module}.${entry.member}`,
      raw: entry.raw,
      kind: "symbol",
    }));
  return [...stale, ...symbols];
}

/** 对 diff 新增行做检查；行号映射回新文件行号（未改动的历史行不追讨）。 */
export function findStaleDocPathsInChangedLines(
  diffText,
  file,
  exists = existsSync,
  filesByName = sourceFilesByName(),
) {
  return parseAddedLines(diffText).flatMap(({ line, text }) =>
    findStaleDocPaths(text, file, exists, filesByName).map((entry) => ({ ...entry, line })),
  );
}

function collectMarkdown(dir) {
  const out = [];
  if (!existsSync(dir)) return out;
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) {
      // 当前设计采用 `<domain>/review/`，其余 reviews 与 deepening 也容纳历史证据。
      if (["reviews", "review", "deepening"].includes(entry.name)) continue;
      out.push(...collectMarkdown(full));
    } else if (entry.name.endsWith(".md")) out.push(full);
  }
  return out;
}

function isChangedOnlyDoc(file) {
  return CHANGED_ONLY_DIRS.some((dir) => file.startsWith(`${dir}/`) && file.endsWith(".md"));
}

function main() {
  const problems = [];
  for (const dir of SCAN_DIRS) {
    for (const file of collectMarkdown(path.join(repoRoot, dir))) {
      problems.push(
        ...findStaleDocPaths(
          readFileSync(file, "utf8"),
          path.relative(repoRoot, file).replace(/\\/g, "/"),
        ),
      );
    }
  }
  for (const rel of SCAN_FILES) {
    const abs = path.join(repoRoot, rel);
    if (existsSync(abs)) {
      problems.push(...findStaleDocPaths(readFileSync(abs, "utf8"), rel));
    }
  }

  let baseArg = null;
  try {
    baseArg = parseBaseArg(process.argv.slice(2));
  } catch (error) {
    console.error(`[check-doc-source-paths] ${String(error)}`);
    console.error("usage: node scripts/check-doc-source-paths.mjs [--base <ref>]");
    process.exit(1);
  }
  if (baseArg) {
    const git = createGit(repoRoot);
    const { base } = resolveBase(git, baseArg);
    const changed = changedFiles(git, base, { diffFilter: "ACMR" }).files.filter(isChangedOnlyDoc);
    for (const rel of changed) {
      const abs = path.join(repoRoot, rel);
      if (!existsSync(abs)) continue;
      const diff = git(["diff", "-U0", base, "--", rel], { optional: true, trim: false }) ?? "";
      if (!diff.trim()) {
        // 未跟踪 / 新文件没有 diff：按全量检查。
        problems.push(...findStaleDocPaths(readFileSync(abs, "utf8"), rel));
      } else {
        problems.push(...findStaleDocPathsInChangedLines(diff, rel));
      }
    }
  }

  if (problems.length === 0) {
    const scopeLabel = baseArg
      ? `${SCAN_DIRS.join(", ")}, changed-only maps`
      : SCAN_DIRS.join(", ");
    console.log(`[check-doc-source-paths] OK (${scopeLabel})`);
    return;
  }
  console.error(`[check-doc-source-paths] ${problems.length} stale reference(s):`);
  for (const problem of problems) {
    const label = problem.kind === "symbol" ? "symbol" : "path";
    console.error(`  ${problem.file}:${problem.line} ${label} \`${problem.raw}\` does not exist`);
  }
  console.error(
    "[check-doc-source-paths] Update the path, remove the claim, or add `doc-path-allow: <reason>`" +
      " (for a receiver variable such as `engine.resize`, use `doc-path-allow: receiver variable`).",
  );
  process.exit(1);
}

const isMain =
  Boolean(process.argv[1]) &&
  path.resolve(process.argv[1]).toLowerCase() === fileURLToPath(import.meta.url).toLowerCase();

if (isMain) {
  main();
}
