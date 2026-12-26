#!/usr/bin/env node
/**
 * Read-only review prompt context generator.
 *
 * Prints the fixed point, snapshot manifest summary and candidate→commit mapping
 * so dispatch prompts can reuse one generated block instead of retyping it.
 *
 * Usage:
 *   pnpm --dir adlo run review:prompt -- --phase r1 --rev 3 [--manifest <path>] [--progress <path>] [--scope <name>]
 */
import { existsSync, readdirSync, readFileSync } from "node:fs";
import path from "node:path";
import process from "node:process";
import { spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";
import { findLatestProgressFile } from "./check-review-gate.mjs";

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..", "..");

/** Parse the fields and scope ownership table out of a review-snapshot manifest. */
export function parseManifest(text) {
  const read = (pattern) => pattern.exec(text)?.[1]?.trim() ?? null;
  const phase = read(/^- phase:\s*`([^`]+)`/m);
  const base = read(/^- base:\s*`([^`]+)`/m);
  const commitsText = read(/^- commits:\s*(\d+)/m);
  const filesText = read(/^- files:\s*(\d+)/m);
  const scopes = [];
  const ownershipIndex = text.search(/^## Scope ownership\s*$/m);
  if (ownershipIndex >= 0) {
    const after = text.slice(ownershipIndex).split(/\r?\n/).slice(1);
    let current = null;
    for (const line of after) {
      if (/^## /.test(line)) break;
      const header = /^### (.+?) \((\d+)\)\s*$/.exec(line);
      if (header) {
        current = { name: header[1].trim(), count: Number(header[2]), files: [] };
        scopes.push(current);
      } else if (current && line.startsWith("- ")) {
        current.files.push(line.slice(2).trim());
      }
    }
  }
  return {
    phase,
    base,
    commits: commitsText === null ? null : Number(commitsText),
    files: filesText === null ? null : Number(filesText),
    scopes,
  };
}

/** Parse the `## 候选与落地` table rows from a progress file. */
export function parseCandidateRows(progressText) {
  const rows = [];
  for (const line of progressText.replace(/\r?\n/g, "\n").split("\n")) {
    if (!line.startsWith("|")) continue;
    const cells = line
      .split("|")
      .slice(1, -1)
      .map((cell) => cell.trim());
    if (cells.length < 7 || !/^C\d+$/.test(cells[0])) continue;
    rows.push({
      code: cells[0],
      ledgerId: cells[1],
      title: cells[2],
      strength: cells[3],
      dependency: cells[4],
      status: cells[5],
      commit: cells[6],
    });
  }
  return rows;
}

/** Build the Markdown context block handed to review subagents. */
export function buildReviewPromptContext({
  worktree = ROOT,
  manifestPath,
  phase,
  rev,
  manifest,
  candidates,
  diffShortstat,
  scopeFilter,
}) {
  const scopes = scopeFilter
    ? manifest.scopes.filter((scope) => scope.name === scopeFilter)
    : manifest.scopes;
  const lines = [
    "## 审查上下文（review-prompt 生成）",
    "",
    `- 工作树：\`${worktree}\``,
    `- 固定点 base：\`${manifest.base ?? "—"}\``,
    `- phase / rev：${phase ?? manifest.phase ?? "—"} / ${rev ?? "—"}`,
    `- 本轮快照统计：commits=${manifest.commits ?? "—"} files=${manifest.files ?? "—"}` +
      (diffShortstat ? `；diff=${diffShortstat}` : ""),
    `- 快照 manifest：\`${manifestPath}\``,
    "- scope ownership：",
  ];
  if (scopes.length === 0) {
    lines.push(`  - （manifest 未列出${scopeFilter ? ` scope ${scopeFilter}` : " scope"}）`);
  } else {
    for (const scope of scopes) {
      lines.push(`  - ${scope.name} (${scope.count} files)`);
    }
  }
  lines.push("- 候选 → 提交 → 标题（来自进度文件）：");
  if (!candidates || candidates.length === 0) {
    lines.push("  - （进度文件未找到候选表行）");
  } else {
    for (const row of candidates) {
      const commit = row.commit ? ` — 落地提交 \`${row.commit}\`` : "";
      lines.push(`  - ${row.code} / ${row.ledgerId} — ${row.title} — ${row.status}${commit}`);
    }
  }
  return `${lines.join("\n")}\n`;
}

function parseArgs(argv) {
  const options = {
    phase: "r1",
    rev: null,
    manifest: null,
    progress: null,
    scope: null,
    help: false,
  };
  for (let index = 0; index < argv.length; index += 1) {
    const arg = argv[index];
    if (arg === "--phase") options.phase = argv[++index] ?? "r1";
    else if (arg === "--rev") options.rev = Number(argv[++index]);
    else if (arg === "--manifest") options.manifest = argv[++index] ?? null;
    else if (arg === "--progress") options.progress = argv[++index] ?? null;
    else if (arg === "--scope") options.scope = argv[++index] ?? null;
    else if (arg === "--help" || arg === "-h") options.help = true;
    else throw new Error(`unknown argument: ${arg}`);
  }
  return options;
}

function findLatestManifest(reviewDir, phase, rev) {
  if (!existsSync(reviewDir)) return null;
  const names = readdirSync(reviewDir)
    .map((name) => {
      const matched = new RegExp(`^manifest-${phase}-rev(\\d+)\\.md$`).exec(name);
      return matched ? { name, rev: Number(matched[1]) } : null;
    })
    .filter(Boolean)
    .sort((a, b) => b.rev - a.rev);
  if (names.length === 0) return null;
  const target = rev === null ? names[0] : names.find((entry) => entry.rev === rev);
  return target ? path.join(reviewDir, target.name) : null;
}

function main() {
  const options = parseArgs(process.argv.slice(2).filter((arg) => arg !== "--"));
  if (options.help) {
    console.log(
      "usage: node scripts/review-prompt.mjs [--phase r1|r2] [--rev N] [--manifest <path>] [--progress <path>] [--scope <name>]",
    );
    return;
  }
  const manifestPath = options.manifest
    ? path.resolve(ROOT, options.manifest)
    : findLatestManifest(path.join(ROOT, ".review-diffs"), options.phase, options.rev);
  if (!manifestPath || !existsSync(manifestPath)) {
    throw new Error(
      `manifest not found (phase=${options.phase}, rev=${options.rev ?? "latest"}); run review-snapshot first or pass --manifest`,
    );
  }
  const manifestText = readFileSync(manifestPath, "utf8");
  const manifest = parseManifest(manifestText);
  const progressPath = options.progress
    ? path.resolve(ROOT, options.progress)
    : findLatestProgressFile(ROOT);
  const candidates =
    progressPath && existsSync(progressPath)
      ? parseCandidateRows(readFileSync(progressPath, "utf8"))
      : [];
  let diffShortstat = null;
  if (manifest.base) {
    const diff = spawnSync("git", ["-C", ROOT, "diff", "--shortstat", `${manifest.base}...HEAD`], {
      encoding: "utf8",
    });
    if (diff.status === 0) diffShortstat = (diff.stdout ?? "").trim() || null;
  }
  process.stdout.write(
    buildReviewPromptContext({
      worktree: ROOT,
      manifestPath,
      phase: options.phase,
      rev: options.rev,
      manifest,
      candidates,
      diffShortstat,
      scopeFilter: options.scope,
    }),
  );
}

const isMain = process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url);
if (isMain) {
  try {
    main();
  } catch (error) {
    console.error(`[review-prompt] ${error.message}`);
    process.exit(1);
  }
}
