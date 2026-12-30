/**
 * Removed-technology reference guard: after the full Rune migration, current
 * code comments and current-state docs must not point at deleted Tauri/React/
 * frontend paths, removed dev/preview commands, or obsolete gates.
 *
 * Historical material (ADRs, knowledge-base notes, archived review/progress
 * records, retired rules/skills) is deliberately excluded; a line may opt out
 * with `removed-ref-allow` (or `stale-term-allow`) for an explicit history note.
 *
 * Usage: `node scripts/check-removed-refs.mjs`
 */
import fs from "node:fs";
import path from "node:path";
import process from "node:process";
import { fileURLToPath } from "node:url";

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..", "..");

export const REMOVED_REFS = [
  { term: "adlo/src-tauri", hint: "Tauri source tree was removed; use the Rune/backend paths" },
  { term: "adlo/frontend", hint: "React frontend was removed; use adlo/rune-app/src" },
  { term: "src-tauri/src", hint: "Tauri source tree was removed" },
  { term: "frontend/src", hint: "React frontend was removed; use adlo/rune-app/src" },
  { term: "dev:tauri", hint: "removed; run `pnpm --dir adlo run dev` (Rune)" },
  { term: "dev:preview", hint: "removed; Rune is the single UI target" },
  { term: "dev:status", hint: "removed; use worktree:env / dev logs" },
  { term: "check:changed", hint: "removed; use check:fast / check:repo / test-scripts" },
  { term: "check:review:since", hint: "removed; use check:fast" },
  { term: "browser_site_meta_clear", hint: "removed Tauri command; describe the service write path" },
  { term: "httpBridge", hint: "removed frontend bridge; Rune uses transport.rs/adl-server HTTP" },
  { term: "Plan C Task", hint: "removed planning reference; describe the current endpoint contract" },
];

const SELF_FILES = new Set([
  "adlo/scripts/check-removed-refs.mjs",
  "adlo/scripts/check-removed-refs.test.mjs",
]);
const EXCLUDED_DIRS = new Set([
  ".git",
  ".codegraph",
  ".adl-instance",
  ".adl-logs",
  ".run-logs",
  ".review-diffs",
  "node_modules",
  "target",
  "dist",
]);
const CODE_EXT = /\.(rs|mjs|cjs|js|jsx|ts|tsx|json|toml|ya?ml|css|html|sh|ps1)$/i;
const DOC_EXT = /\.md$/i;

const CODE_DIRS = [
  "adlo/scripts",
  "adlo/rune-app/src",
  "adlo/crates",
  "adlo/browser-engine/src",
  "adlo/packages",
  "adlo/resources",
  ".github",
  ".husky",
];
const CODE_FILES = [
  "adlo/Cargo.toml",
  "adlo/package.json",
  "adlo/Cargo.lock",
  ".gitattributes",
  ".prettierignore",
  ".gitignore",
  "adlo/pnpm-workspace.yaml",
  "adlo/pnpm-lock.yaml",
];
// Design-system/operations pages intentionally keep historical React/CSS
// references marked as reference material; current-state docs only here.
const DOC_DIRS = [
  "docs/architecture/current",
  "docs/development",
  "docs/agents",
  "docs/runbooks",
  "adlo/resources/runbooks",
];
const DOC_FILES = [
  "README.md",
  "README.en.md",
  "CONTRIBUTING.md",
  "SECURITY.md",
  "AGENTS.md",
  "CONTEXT.md",
  "GLOSSARY.md",
  "RELEASE-CHECKLIST.md",
  "adlo/AGENTS.md",
  "adlo/README.md",
  "adlo/CONTRIBUTING.md",
  "adlo/rune-app/README.md",
  "adlo/browser-engine/README.md",
];

const HISTORY_MARKER_RE =
  /removed-ref-allow|stale-term-allow|migrated from|已删除|已停用|历史|legacy|was removed|were removed|deleted on purpose/i;

export function scanRemovedRefs(text, file = "<memory>") {
  const violations = [];
  text.split(/\r?\n/).forEach((line, index) => {
    if (HISTORY_MARKER_RE.test(line)) {
      return;
    }
    for (const rule of REMOVED_REFS) {
      if (line.includes(rule.term)) {
        violations.push({
          file,
          line: index + 1,
          term: rule.term,
          hint: rule.hint,
          text: line.trim().slice(0, 160),
        });
      }
    }
  });
  return violations;
}

function walk(root, dirAbsolute, pattern, out) {
  if (!fs.existsSync(dirAbsolute)) return;
  for (const entry of fs.readdirSync(dirAbsolute, { withFileTypes: true })) {
    if (entry.isDirectory()) {
      if (EXCLUDED_DIRS.has(entry.name)) continue;
      walk(root, path.join(dirAbsolute, entry.name), pattern, out);
      continue;
    }
    if (!entry.isFile() || !pattern.test(entry.name)) continue;
    const absolute = path.join(dirAbsolute, entry.name);
    const relative = path.relative(root, absolute).replace(/\\/g, "/");
    if (SELF_FILES.has(relative)) continue;
    out.push({ absolute, relative });
  }
}

/** Collect current code/config files plus current-state docs (historical docs excluded). */
export function collectRemovedRefFiles(root = ROOT) {
  const out = [];
  for (const dir of CODE_DIRS) {
    walk(root, path.join(root, dir), CODE_EXT, out);
  }
  for (const file of CODE_FILES) {
    const absolute = path.join(root, file);
    if (fs.existsSync(absolute) && CODE_EXT.test(file) && !SELF_FILES.has(file)) {
      out.push({ absolute, relative: file });
    }
  }
  for (const dir of DOC_DIRS) {
    walk(root, path.join(root, dir), DOC_EXT, out);
  }
  for (const file of DOC_FILES) {
    const absolute = path.join(root, file);
    if (fs.existsSync(absolute) && DOC_EXT.test(file) && !SELF_FILES.has(file)) {
      out.push({ absolute, relative: file });
    }
  }
  const seen = new Set();
  return out.filter((entry) => {
    if (seen.has(entry.relative)) return false;
    seen.add(entry.relative);
    return true;
  });
}

function main() {
  const files = collectRemovedRefFiles();
  const violations = [];
  for (const { absolute, relative } of files) {
    let text;
    try {
      text = fs.readFileSync(absolute, "utf8");
    } catch {
      continue;
    }
    violations.push(...scanRemovedRefs(text, relative));
  }
  if (violations.length > 0) {
    console.error(`[check-removed-refs] found ${violations.length} removed-technology reference(s):`);
    for (const violation of violations) {
      console.error(
        `  ${violation.file}:${violation.line}  [${violation.term}] ${violation.hint}\n    ${violation.text}`,
      );
    }
    console.error(
      "[check-removed-refs] update the comment/doc to the current Rune/backend wording, or add `removed-ref-allow` for an intentional history note.",
    );
    process.exit(1);
  }
  console.log(`[check-removed-refs] OK (${files.length} files scanned)`);
}

const isMain =
  Boolean(process.argv[1]) &&
  path.resolve(process.argv[1]).toLowerCase() === fileURLToPath(import.meta.url).toLowerCase();

if (isMain) {
  main();
}
