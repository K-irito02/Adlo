#!/usr/bin/env node
/**
 * CSS changes on the current diff must be backed by real computed-style evidence
 * recorded in the changed progress file (root-cause-to-close / architecture-deepening),
 * or carry an explicit `ui-evidence-allow: <reason>` marker.
 *
 * Accepted evidence tokens: `ui-probe` or `getComputedStyle`.
 *
 * Usage: node scripts/check-ui-evidence.mjs [--base <ref>]
 *   default base = merge-base(origin/HEAD, HEAD) falling back to origin/main.
 */
import fs from "node:fs";
import path from "node:path";
import process from "node:process";
import { fileURLToPath } from "node:url";
import { changedFiles, createGit, resolveBase, resolveRepoRoot } from "./lib/git-scope.mjs";

const scriptDir = path.dirname(fileURLToPath(import.meta.url));
const ROOT = path.resolve(scriptDir, "../..");

const UI_CSS_RE = /^adlo\/frontend\/src\/.+\.css$/;
const GENERATED_CSS_RE = /^adlo\/frontend\/src\/styles\/vendor\//;
export const PROGRESS_DIRS = [
  /^docs\/root-cause-to-close\/[^/]+\/progress-[^/]+\.md$/,
  /^docs\/architecture\/deepening\/[^/]+\/progress-[^/]+\.md$/,
];

export function isUiCssFile(relPath) {
  const normalized = relPath.replace(/\\/g, "/");
  return UI_CSS_RE.test(normalized) && !GENERATED_CSS_RE.test(normalized);
}

export function isProgressFile(relPath) {
  const normalized = relPath.replace(/\\/g, "/");
  return PROGRESS_DIRS.some((pattern) => pattern.test(normalized));
}

export function hasUiEvidence(text) {
  return /\bui-probe\b|\bgetComputedStyle\b/.test(text);
}

export function hasAllowMarker(text) {
  return /\bui-evidence-allow\b/.test(text);
}

/**
 * @param {{ cssFiles: string[], progressFiles: { file: string, text: string }[] }} input
 */
export function evaluateUiEvidence({ cssFiles, progressFiles }) {
  if (cssFiles.length === 0) {
    return { ok: true, skipped: true, cssFiles, evidence: [], allowed: [] };
  }
  const evidence = progressFiles
    .filter((entry) => hasUiEvidence(entry.text))
    .map((entry) => entry.file);
  const allowed = progressFiles
    .filter((entry) => hasAllowMarker(entry.text))
    .map((entry) => entry.file);
  return {
    ok: evidence.length > 0 || allowed.length > 0,
    skipped: false,
    cssFiles,
    evidence,
    allowed,
    progressFiles: progressFiles.map((entry) => entry.file),
  };
}

function parseArgs(argv) {
  const options = { base: "merge-base" };
  for (let index = 0; index < argv.length; index += 1) {
    const arg = argv[index];
    if (arg === "--base") {
      options.base = argv[++index] ?? "merge-base";
    } else if (arg === "--help" || arg === "-h") {
      console.log("usage: node scripts/check-ui-evidence.mjs [--base <ref>]");
      process.exit(0);
    } else {
      throw new Error(`unknown argument: ${arg}`);
    }
  }
  return options;
}

function main() {
  const options = parseArgs(process.argv.slice(2));
  const repoRoot = resolveRepoRoot(ROOT);
  if (!repoRoot) {
    console.error("[ui-evidence] not inside a git repo");
    process.exit(1);
  }
  const git = createGit(repoRoot);
  const { base } = resolveBase(git, options.base);
  const { files: repoChanged } = changedFiles(git, base);
  const cssFiles = repoChanged.filter(isUiCssFile);
  const progressFiles = repoChanged
    .filter(isProgressFile)
    .map((file) => {
      const absolute = path.join(repoRoot, file);
      return fs.existsSync(absolute) ? { file, text: fs.readFileSync(absolute, "utf8") } : null;
    })
    .filter(Boolean);

  const result = evaluateUiEvidence({ cssFiles, progressFiles });
  if (result.skipped) {
    console.log("[ui-evidence] OK (no CSS changes)");
    return;
  }
  if (!result.ok) {
    console.error("[ui-evidence] FAILED: CSS changed without computed-style evidence.");
    for (const file of cssFiles) {
      console.error(`  - CSS: ${file}`);
    }
    if (progressFiles.length === 0) {
      console.error("  - changed progress file: (none)");
    } else {
      for (const entry of progressFiles) {
        console.error(
          `  - changed progress file: ${entry.file} (no ui-probe/getComputedStyle evidence)`,
        );
      }
    }
    console.error(
      "[ui-evidence] Record light/dark `ui-probe` or `getComputedStyle` evidence in a changed progress file, or add `ui-evidence-allow: <reason>` for an intentional exception.",
    );
    process.exit(1);
  }
  if (result.evidence.length > 0) {
    console.log(`[ui-evidence] OK (CSS changes covered by ${result.evidence.join(", ")})`);
  } else {
    console.log(`[ui-evidence] OK (explicit allow marker in ${result.allowed.join(", ")})`);
  }
}

const isMain =
  process.argv[1] && path.resolve(process.argv[1]) === path.resolve(fileURLToPath(import.meta.url));
if (isMain) {
  try {
    main();
  } catch (error) {
    console.error(`[ui-evidence] ${error instanceof Error ? error.message : String(error)}`);
    process.exit(1);
  }
}
