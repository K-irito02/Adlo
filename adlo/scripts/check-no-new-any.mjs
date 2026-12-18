/**
 * Ratchet guard: no **new** `as any` / `as unknown as` in store code or store tests.
 *
 * The store layer's tests seed state through `as any` casts; a rename inside the
 * store then compiles clean and only fails at runtime — which is exactly how a
 * 60-file refactor turned into a 6-round debugging loop. Existing occurrences are
 * grandfathered: this check only looks at **added lines in the staged diff**, so
 * the codebase can be cleaned up incrementally without a flag day.
 *
 * Opt-out: put `no-new-any-allow` on the added line (rare; justify in review).
 *
 * Usage: `node scripts/check-no-new-any.mjs` (pre-commit; reads the staged diff)
 *        `node scripts/check-no-new-any.mjs --base <ref>` (check:changed; worktree vs base)
 */
import path from "node:path";
import process from "node:process";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { changedFiles, createGit, resolveRepoRoot } from "./lib/git-scope.mjs";

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..", "..");
const DIFF_PATHS = ["adlo/frontend/src/app/stores"];
const BANNED = /\bas any\b|\bas unknown as\b/;
const git = createGit(resolveRepoRoot(ROOT) ?? ROOT);

function parseArgs(argv) {
  let base = null;
  for (let i = 0; i < argv.length; i += 1) {
    const arg = argv[i];
    if (arg === "--base") {
      base = argv[i + 1] ?? null;
      i += 1;
      if (!base) {
        throw new Error("missing value for --base");
      }
    } else {
      throw new Error(`unknown argument: ${arg}`);
    }
  }
  return { base };
}

function isBannedLine(added) {
  if (added.includes("no-new-any-allow")) {
    return false;
  }
  // 注释/文档行里的示例文本不算类型逃逸（曾把「避免 as any」这句注释判成违规）。
  if (/^\s*(\/\/|\*|\/\*)/.test(added)) {
    return false;
  }
  return BANNED.test(added);
}

export function scanDiffText(diffText) {
  const violations = [];
  let currentFile = null;
  for (const line of diffText.split(/\r?\n/)) {
    if (line.startsWith("+++ b/")) {
      currentFile = line.slice("+++ b/".length);
      continue;
    }
    if (!line.startsWith("+") || line.startsWith("+++")) {
      continue;
    }
    const added = line.slice(1);
    if (isBannedLine(added)) {
      violations.push({ file: currentFile ?? "<unknown>", text: added.trim().slice(0, 160) });
    }
  }
  return violations;
}

/** 未跟踪新文件整文件都是新增行：按与 diff 新增行同一套规则扫描。 */
export function scanFileText(file, text) {
  const violations = [];
  String(text ?? "")
    .split(/\r?\n/)
    .forEach((line) => {
      if (isBannedLine(line)) {
        violations.push({ file, text: line.trim().slice(0, 160) });
      }
    });
  return violations;
}

function isStorePath(file) {
  return DIFF_PATHS.some((dir) => file === dir || file.startsWith(`${dir}/`));
}

/**
 * `--base` 口径同时扫描未跟踪新文件（`git diff` 不包含它们）；
 * `--cached` 口径用于 pre-commit，只扫描已暂存内容。
 */
export function collectViolations(git, base, repoRoot) {
  const diffText = base
    ? git(["diff", base, "-U0", "--", ...DIFF_PATHS], { trim: false })
    : git(["diff", "--cached", "-U0", "--", ...DIFF_PATHS], { trim: false });
  const violations = scanDiffText(diffText);
  if (!base) {
    return violations;
  }
  const { untracked } = changedFiles(git, base);
  for (const file of untracked) {
    if (!isStorePath(file)) {
      continue;
    }
    violations.push(...scanFileText(file, readFileSync(path.join(repoRoot, file), "utf8")));
  }
  return violations;
}

function main() {
  let options;
  try {
    options = parseArgs(process.argv.slice(2));
  } catch (error) {
    console.error(`[check-no-new-any] ${String(error)}`);
    console.error("usage: node scripts/check-no-new-any.mjs [--base <ref>]");
    process.exit(1);
  }
  let violations;
  try {
    violations = collectViolations(git, options.base, ROOT);
  } catch (error) {
    console.error(`[check-no-new-any] failed to collect violations: ${String(error)}`);
    process.exit(1);
  }
  if (violations.length === 0) {
    console.log(
      options.base
        ? `[check-no-new-any] OK (no new type-erasing casts vs ${options.base})`
        : "[check-no-new-any] OK (no new type-erasing casts in store diff)",
    );
    return;
  }
  console.error(`[check-no-new-any] ${violations.length} new type-erasing cast(s):`);
  for (const violation of violations) {
    console.error(`  ${violation.file}: ${violation.text}`);
  }
  console.error(
    "[check-no-new-any] Seed store state with `satisfies Partial<StoreState>` or a typed helper instead of `as any`; it erases exactly the checks that catch a broken refactor.",
  );
  process.exit(1);
}

const isMain =
  Boolean(process.argv[1]) &&
  path.resolve(process.argv[1]).toLowerCase() === fileURLToPath(import.meta.url).toLowerCase();

if (isMain) {
  main();
}
