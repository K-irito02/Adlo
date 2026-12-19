#!/usr/bin/env node
/**
 * CSS guard-test lint:
 * - `frontend/src/styles/**\/*.test.ts` and `frontend/src/**\/*.css.test.ts`
 *   that read CSS must declare a Vitest environment (`@vitest-environment`)
 *   and reuse the single-source rule extractor `styles/testing/cssRules.ts`.
 * - Canonical extractor names must not be redefined locally.
 *
 * Usage: node scripts/check-css-guard-tests.mjs
 */
import fs from "node:fs";
import path from "node:path";
import process from "node:process";
import { fileURLToPath } from "node:url";

const scriptDir = path.dirname(fileURLToPath(import.meta.url));
const ROOT = path.resolve(scriptDir, "../..");
const FRONTEND_SRC = path.join(ROOT, "adlo/frontend/src");

const CANONICAL_HELPERS = [
  "findRuleGroups",
  "ruleBody",
  "exactRuleBody",
  "listRuleGroups",
  "allExactRuleBodies",
  "listRulesUsingClass",
];
const ENV_RE = /^\s*\/\/\s*@vitest-environment\s+(node|jsdom)\s*$/;
const CSS_RULES_IMPORT_RE = /from\s+["'][^"']*testing\/cssRules(?:\.ts)?["']/;
const LOCAL_HELPER_RE = new RegExp(
  `^\\s*(?:export\\s+)?(?:async\\s+)?function\\s+(${CANONICAL_HELPERS.join("|")})\\b`,
);
/** 负向原始选择器断言：属性选择器字面量（如 `[data-axis='horizontal']`）极易写成永不命中的空转守卫。 */
const RAW_NEGATIVE_ATTRIBUTE_SELECTOR_RE = /\.not\.toContain\s*\(\s*(['"`])\s*\[/;

export function isCssGuardTest(relPath) {
  const normalized = relPath.replace(/\\/g, "/");
  if (!normalized.startsWith("adlo/frontend/src/")) return false;
  if (normalized.endsWith(".css.test.ts")) return true;
  return /^adlo\/frontend\/src\/styles\/.*\.test\.ts$/.test(normalized);
}

export function scanCssGuardTest(relPath, text) {
  const file = relPath.replace(/\\/g, "/");
  if (!isCssGuardTest(file)) return [];
  const readsCss = /readFileSync\s*\(/.test(text) && /\.css/.test(text);
  if (!readsCss) return [];

  const issues = [];
  const lines = text.split(/\r?\n/);
  if (!lines.slice(0, 3).some((line) => ENV_RE.test(line))) {
    issues.push({
      file,
      line: 1,
      message: "missing `// @vitest-environment node|jsdom` directive near the top",
    });
  }
  if (!CSS_RULES_IMPORT_RE.test(text)) {
    issues.push({
      file,
      line: 1,
      message:
        "reads CSS without importing `styles/testing/cssRules` (single-source rule extractor)",
    });
  }
  lines.forEach((line, index) => {
    const match = LOCAL_HELPER_RE.exec(line);
    if (match) {
      issues.push({
        file,
        line: index + 1,
        message: `duplicates canonical helper \`${match[1]}\`; import it from \`styles/testing/cssRules\``,
      });
    }
    if (RAW_NEGATIVE_ATTRIBUTE_SELECTOR_RE.test(line)) {
      issues.push({
        file,
        line: index + 1,
        message:
          "negative selector assertion on a raw attribute-selector literal; use `listRulesUsingClass` / `listRuleGroups` with a positive-control self-check instead of string containment",
      });
    }
  });
  return issues;
}

walkTests(FRONTEND_SRC, []);

function walkTests(dir, out) {
  if (!fs.existsSync(dir)) return out;
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    const absolute = path.join(dir, entry.name);
    if (entry.isDirectory()) {
      walkTests(absolute, out);
    } else if (entry.isFile() && entry.name.endsWith(".test.ts")) {
      out.push(absolute);
    }
  }
  return out;
}

export function scanRepository(root = ROOT) {
  const frontendSrc = path.join(root, "adlo/frontend/src");
  const files = walkTests(frontendSrc, []);
  const issues = [];
  for (const absolute of files) {
    const relPath = path.relative(root, absolute).replace(/\\/g, "/");
    if (!isCssGuardTest(relPath)) continue;
    const text = fs.readFileSync(absolute, "utf8");
    issues.push(...scanCssGuardTest(relPath, text));
  }
  return issues;
}

function main() {
  const issues = scanRepository(ROOT);
  if (issues.length > 0) {
    console.error(`[css-guard-tests] found ${issues.length} violation(s):`);
    for (const issue of issues) {
      console.error(`  - ${issue.file}:${issue.line} ${issue.message}`);
    }
    console.error(
      "[css-guard-tests] Use `// @vitest-environment node` (or jsdom when DOM is needed), import `styles/testing/cssRules.ts`, and remove duplicated rule extractors.",
    );
    process.exit(1);
  }
  console.log("[css-guard-tests] OK (CSS guard tests use cssRules + declared environment)");
}

const isMain =
  process.argv[1] && path.resolve(process.argv[1]) === path.resolve(fileURLToPath(import.meta.url));
if (isMain) {
  try {
    main();
  } catch (error) {
    console.error(`[css-guard-tests] ${error instanceof Error ? error.message : String(error)}`);
    process.exit(1);
  }
}
