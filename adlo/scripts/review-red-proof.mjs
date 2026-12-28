#!/usr/bin/env node
/**
 * Red-proof helper for root-cause-to-close P4 tests-ack: runs one frontend,
 * node or Rust test against an isolated copy of `adlo` where selected source
 * files (or selected diff hunks) are reverted to a base ref. The live worktree
 * is not mutated, so other tests / gates can run concurrently.
 *
 * Usage:
 *   node scripts/review-red-proof.mjs --test <test-file> --revert <source-file> [options]
 *   node scripts/review-red-proof.mjs --test <test-file> --revert-hunk <file>:<hunk|start-end> [options]
 *   node scripts/review-red-proof.mjs --from-tests-ack <tests-ack-r1-revN.md> [--revert ...]
 *   pnpm --dir adlo run review:red-proof -- --from-tests-ack .review-diffs/tests-ack-r1-rev1.md
 *
 * Batch mode (`--from-tests-ack`) reads every new/changed test case from the
 * generated ack template. Without explicit revert selectors it derives each
 * case's revert targets from the same snapshot directory's manifest scope
 * ownership (non-test files in the test's scope) and base from state JSON.
 * Pass --revert / --revert-hunk to override the target list for every case.
 *
 * Revert selectors:
 *   --revert <file>                         whole file back to --base
 *   --revert-hunk <file>:<N>                one 1-based hunk from `git diff -U0 --base`
 *   --revert-hunk <file>:<start>-<end>      every hunk overlapping that new-file line range
 *
 * Options:
 *   --base <ref>     base revision for reverted sources (default HEAD; batch uses state base)
 *   --name <text>    vitest -t filter (test title substring)
 *   --timeout <ms>   test timeout (default 180000)
 *   --from-tests-ack <file>  batch-run all test cases from a tests-ack file
 *   --record-ack     batch mode: write actual PASS revert evidence into unchecked ack lines
 *   --concise-ack    with --record-ack: summarize reverted files (paths only, cap at 3 + count)
 *   --help
 */
import { spawnSync } from "node:child_process";
import {
  cpSync,
  existsSync,
  lstatSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  rmdirSync,
  rmSync,
  symlinkSync,
  unlinkSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import process from "node:process";
import { fileURLToPath } from "node:url";
import { activeLoggedJobs } from "./run-logged.mjs";
import { parseTestsAckLine, readManifestScopeFiles } from "./review-snapshot.mjs";

const SCRIPT_PATH = fileURLToPath(import.meta.url);
const ADLO_DIR = path.resolve(path.dirname(SCRIPT_PATH), "..");
const REPO_ROOT = path.resolve(ADLO_DIR, "..");
const FRONTEND_DIR = path.join(ADLO_DIR, "frontend");

export function parseArgs(argv) {
  const options = {
    help: false,
    test: null,
    reverts: [],
    revertHunks: [],
    base: "HEAD",
    baseExplicit: false,
    fromTestsAck: null,
    name: null,
    timeoutMs: 180_000,
    recordAck: false,
    conciseAck: false,
  };
  for (let index = 0; index < argv.length; index += 1) {
    const arg = argv[index];
    if (arg === "--" || arg === "-h" || arg === "--help") {
      if (arg === "--") continue;
      options.help = true;
      continue;
    }
    const next = () => {
      const value = argv[index + 1];
      if (value === undefined) throw new Error(`missing value for ${arg}`);
      index += 1;
      return value;
    };
    if (arg === "--test") {
      options.test = next();
    } else if (arg === "--revert") {
      options.reverts.push(next());
    } else if (arg === "--revert-hunk") {
      options.revertHunks.push(next());
    } else if (arg === "--base") {
      options.base = next();
      options.baseExplicit = true;
    } else if (arg === "--from-tests-ack") {
      options.fromTestsAck = next();
    } else if (arg === "--name") {
      options.name = next();
    } else if (arg === "--record-ack") {
      options.recordAck = true;
    } else if (arg === "--concise-ack") {
      options.conciseAck = true;
    } else if (arg === "--timeout") {
      const value = Number(next());
      if (!Number.isFinite(value) || value <= 0) throw new Error("--timeout must be positive ms");
      options.timeoutMs = value;
    } else {
      throw new Error(`unknown argument: ${arg}`);
    }
  }
  if (options.help) return options;
  if (options.recordAck && !options.fromTestsAck) {
    throw new Error("--record-ack requires --from-tests-ack <file>");
  }
  if (options.conciseAck && !options.recordAck) {
    throw new Error("--concise-ack requires --record-ack");
  }
  if (options.fromTestsAck) {
    if (options.test) {
      throw new Error("use either --from-tests-ack <file> or --test <file>, not both");
    }
    return options;
  }
  if (!options.test) throw new Error("--test is required (or --from-tests-ack <file>)");
  if (options.reverts.length === 0 && options.revertHunks.length === 0) {
    throw new Error(
      "at least one --revert <source-file> or --revert-hunk <file>:<selector> is required",
    );
  }
  return options;
}

function git(args, options = {}) {
  return spawnSync("git", ["-C", REPO_ROOT, ...args], {
    encoding: options.encoding ?? "utf8",
    maxBuffer: 64 * 1024 * 1024,
  });
}

function toRepoRelative(input, { mustExist = true } = {}) {
  const candidates = path.isAbsolute(input)
    ? [input]
    : [
        path.join(process.cwd(), input),
        path.join(REPO_ROOT, input),
        path.join(ADLO_DIR, input),
        path.join(FRONTEND_DIR, input),
      ];
  const found = candidates.find((candidate) => existsSync(candidate));
  if (!found && mustExist) {
    throw new Error(`file not found: ${input}`);
  }
  const resolved = path.resolve(found ?? candidates[0]);
  const relative = path.relative(REPO_ROOT, resolved).replace(/\\/g, "/");
  if (!relative || relative.startsWith("../") || path.isAbsolute(relative)) {
    throw new Error(`path is outside repository: ${input}`);
  }
  return relative;
}

const TEST_FILE_PATTERN = /\.(?:test|spec)\.(?:ts|tsx|mts|cts|js|jsx|mjs|cjs)$/i;
const RUST_INTEGRATION_TEST_PATTERN = /(?:^|\/)tests\/(?:.*\/)?[^/]+\.rs$/;

/** Test files and test-support directories are not reverted in auto batch mode. */
export function isTestLikePath(file) {
  const normalized = String(file).replace(/\\/g, "/");
  return (
    TEST_FILE_PATTERN.test(normalized) ||
    /(?:^|\/)__tests__\//.test(normalized) ||
    RUST_INTEGRATION_TEST_PATTERN.test(normalized)
  );
}

function normalizeRepoPath(file) {
  return String(file).replace(/\\/g, "/");
}

const MANUAL_RED_PROOF_MARKER = /manual-red-proof/i;

function collectAckCases(ackText) {
  const seen = new Set();
  const actionable = [];
  const manual = [];
  for (const line of String(ackText ?? "").split(/\r?\n/)) {
    const parsed = parseTestsAckLine(line);
    if (!parsed || /既有用例仅改名/.test(parsed.evidence)) {
      continue;
    }
    const separator = parsed.key.indexOf("::");
    if (separator <= 0 || separator === parsed.key.length - 2) {
      throw new Error(`malformed tests-ack key: ${parsed.key} (expected <file>::<test name>)`);
    }
    const test = normalizeRepoPath(parsed.key.slice(0, separator));
    const name = parsed.key.slice(separator + 2).trim();
    const dedupeKey = `${test}::${name}`;
    if (seen.has(dedupeKey)) {
      continue;
    }
    seen.add(dedupeKey);
    if (MANUAL_RED_PROOF_MARKER.test(parsed.evidence)) {
      manual.push({ test, name, evidence: parsed.evidence });
    } else {
      actionable.push({ test, name });
    }
  }
  return { actionable, manual };
}

/** Parse `- [x] file::test title — evidence` lines into actionable batch test cases. */
export function parseAckBatchCases(ackText) {
  return collectAckCases(ackText).actionable;
}

/** Parse ack lines explicitly marked `manual-red-proof` (intermediate-worktree regressions). */
export function parseAckManualCases(ackText) {
  return collectAckCases(ackText).manual;
}

/**
 * 把批量 red-proof 的实测 PASS 结果回填到未勾选的 ack 行；已人工勾选的行保持原文，
 * 未变红/报错项不回填，审查代理仍需复核证据与实现一致。
 */
export function recordAckEvidence(ackText, results) {
  const evidenceByKey = new Map();
  for (const entry of results ?? []) {
    if (!entry?.passed || !entry.key || !entry.evidence) continue;
    evidenceByKey.set(entry.key, entry.evidence);
  }
  let written = 0;
  const lines = String(ackText ?? "")
    .split(/\r?\n/)
    .map((line) => {
      const parsed = parseTestsAckLine(line);
      if (!parsed || parsed.checked) return line;
      const evidence = evidenceByKey.get(parsed.key);
      if (!evidence) return line;
      written += 1;
      return `- [x] ${parsed.key} — ${evidence}`;
    });
  return { text: lines.join("\n"), written };
}

/** Find the manifest scope owning one file; manifest ownership is exact repo path. */
export function findScopeForFile(scopeMap, file) {
  const target = normalizeRepoPath(file);
  for (const [scope, files] of scopeMap.entries()) {
    if (files.some((entry) => normalizeRepoPath(entry) === target)) {
      return scope;
    }
  }
  return null;
}

/** Changed non-test production files in the same scope are the auto revert set. */
export function revertTargetsForScope(scopeFiles, { testFile = null } = {}) {
  const normalizedTest = testFile ? normalizeRepoPath(testFile) : null;
  const rustTest = Boolean(normalizedTest && /\.rs$/i.test(normalizedTest));
  return scopeFiles.map(normalizeRepoPath).filter((file) => {
    if (file === normalizedTest || isTestLikePath(file)) return false;
    if (rustTest) {
      return file.startsWith("adlo/crates/") || file.startsWith("adlo/src-tauri/");
    }
    return file.startsWith("adlo/frontend/") || file.startsWith("adlo/scripts/");
  });
}

function resolveAckPath(input) {
  if (path.isAbsolute(input)) {
    if (existsSync(input)) return input;
    throw new Error(`tests-ack file not found: ${input}`);
  }
  const candidates = [
    path.resolve(process.cwd(), input),
    path.resolve(REPO_ROOT, input),
    path.resolve(ADLO_DIR, input),
    path.resolve(FRONTEND_DIR, input),
  ];
  const found = candidates.find((candidate) => existsSync(candidate));
  if (!found) {
    throw new Error(`tests-ack file not found: ${input}`);
  }
  return found;
}

/**
 * Build the full batch plan before running any test so a missing manifest /
 * scope / state fails up front instead of halfway through an expensive batch.
 */
export function buildBatchPlanFromAck({
  ackPath,
  ackText = null,
  explicitBase = null,
  reverts = [],
  revertHunks = [],
}) {
  const resolvedAck = path.resolve(ackPath);
  const text = ackText ?? readFileSync(resolvedAck, "utf8");
  const ackName = path.basename(resolvedAck);
  const nameMatch = /^tests-ack-(r1|r2)-rev(\d+)\.md$/.exec(ackName);
  if (!nameMatch) {
    throw new Error(`--from-tests-ack expects a tests-ack-<r1|r2>-rev<N>.md file; got ${ackName}`);
  }
  const phase = nameMatch[1];
  const rev = Number(nameMatch[2]);
  const outDir = path.dirname(resolvedAck);
  const { actionable: cases, manual: manualSkipped } = collectAckCases(text);
  if (cases.length === 0 && manualSkipped.length === 0) {
    throw new Error(`no actionable test cases found in ${resolvedAck}`);
  }

  const statePath = path.join(outDir, `state-${phase}-rev${rev}.json`);
  let base = explicitBase;
  if (!base && existsSync(statePath)) {
    try {
      const state = JSON.parse(readFileSync(statePath, "utf8"));
      if (typeof state?.base === "string" && state.base.trim()) {
        base = state.base.trim();
      }
    } catch (error) {
      throw new Error(`cannot read ${statePath}: ${error.message}`);
    }
  }
  if (!base) {
    base = "HEAD";
  }

  const useExplicitReverts = reverts.length > 0 || revertHunks.length > 0;
  let scopeMap = null;
  let manifestPath = null;
  if (!useExplicitReverts) {
    manifestPath = path.join(outDir, `manifest-${phase}-rev${rev}.md`);
    if (!existsSync(manifestPath)) {
      throw new Error(
        `auto revert needs ${manifestPath}; generate the snapshot in the same directory or pass --revert/--revert-hunk`,
      );
    }
    scopeMap = readManifestScopeFiles(readFileSync(manifestPath, "utf8"));
    if (scopeMap.size === 0) {
      throw new Error(`manifest has no scope ownership: ${manifestPath}`);
    }
  }

  const planned = cases.map((item) => {
    if (useExplicitReverts) {
      return { ...item, base, reverts: [...reverts], revertHunks: [...revertHunks] };
    }
    const scope = findScopeForFile(scopeMap, item.test);
    if (!scope) {
      throw new Error(
        `cannot find ${item.test} in ${manifestPath} scope ownership; pass --revert/--revert-hunk`,
      );
    }
    const scopeFiles = scopeMap.get(scope);
    const isRust = /\.rs$/i.test(item.test);
    if (
      isRust &&
      !isTestLikePath(item.test) &&
      scopeFiles.some((file) => normalizeRepoPath(file) === normalizeRepoPath(item.test))
    ) {
      throw new Error(
        `Rust inline test ${item.test} shares its file with production code; pass --revert-hunk ${item.test}:<start-end> (or explicit --revert) so the test body stays in place`,
      );
    }
    const targets = revertTargetsForScope(scopeFiles, { testFile: item.test });
    if (targets.length === 0) {
      throw new Error(
        `scope "${scope}" has no changed non-test source files for ${item.test}; pass --revert/--revert-hunk`,
      );
    }
    return { ...item, base, reverts: targets, revertHunks: [] };
  });
  return {
    cases: planned,
    manualSkipped,
    base,
    phase,
    rev,
    ackPath: resolvedAck,
    manifestPath,
    statePath: existsSync(statePath) ? statePath : null,
  };
}

function findCargoPackageDir(repoFile) {
  let dir = path.posix.dirname(repoFile);
  while (dir && dir !== ".") {
    if (existsSync(path.join(REPO_ROOT, dir, "Cargo.toml"))) return dir;
    const parent = path.posix.dirname(dir);
    if (parent === dir) break;
    dir = parent;
  }
  return null;
}

function readCargoPackageName(crateDir) {
  const manifest = readFileSync(path.join(REPO_ROOT, crateDir, "Cargo.toml"), "utf8");
  const packageSection = manifest.split(/^\[/m).find((part) => part.startsWith("package]"));
  const matched = packageSection ? /^name\s*=\s*"([^"]+)"/m.exec(packageSection) : null;
  if (!matched) {
    throw new Error(`cannot read [package].name from ${crateDir}/Cargo.toml`);
  }
  return matched[1];
}

function resolveRustTarget(repoFile) {
  const crateDir = findCargoPackageDir(repoFile);
  if (!crateDir) {
    throw new Error(`cannot locate Cargo.toml for Rust test: ${repoFile}`);
  }
  const packageName = readCargoPackageName(crateDir);
  const rel = path.posix.relative(crateDir, repoFile);
  let targetArgs;
  if (rel.startsWith("tests/")) {
    const segments = rel.slice("tests/".length).split("/");
    const testName = segments[0].replace(/\.rs$/, "");
    targetArgs = ["--test", testName];
  } else if (existsSync(path.join(REPO_ROOT, crateDir, "src", "lib.rs"))) {
    targetArgs = ["--lib"];
  } else {
    targetArgs = ["--bins"];
  }
  return {
    kind: "rust",
    file: repoFile,
    repoFile,
    packageName,
    targetArgs,
  };
}

export function resolveTestTarget(input) {
  const absolute = toRepoRelative(input);
  const frontendPrefix = `${path.relative(REPO_ROOT, FRONTEND_DIR).replace(/\\/g, "/")}/`;
  if (absolute.startsWith(frontendPrefix)) {
    return {
      kind: "frontend",
      file: absolute.slice(frontendPrefix.length),
      repoFile: absolute,
    };
  }
  const adloPrefix = `${path.relative(REPO_ROOT, ADLO_DIR).replace(/\\/g, "/")}/`;
  const scriptsPrefix = `${path.relative(REPO_ROOT, path.join(ADLO_DIR, "scripts")).replace(/\\/g, "/")}/`;
  if (absolute.startsWith(scriptsPrefix) && /\.test\.(?:mjs|js)$/.test(absolute)) {
    return {
      kind: "node-test",
      file: absolute.slice(adloPrefix.length),
      repoFile: absolute,
    };
  }
  if (
    /\.rs$/i.test(absolute) &&
    (absolute.startsWith("adlo/crates/") || absolute.startsWith("adlo/src-tauri/"))
  ) {
    return resolveRustTarget(absolute);
  }
  throw new Error(
    `review:red-proof supports frontend tests under adlo/frontend/, node test files under adlo/scripts/, and Rust tests under adlo/crates/ or adlo/src-tauri/: ${input}`,
  );
}

function escapeRegExp(value) {
  return String(value).replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
}

/**
 * Vitest `-t` is a regex against runtime test names. Parameterized titles keep
 * printf placeholders (`%s` / `%d` / …) in source but expand at runtime, so turn
 * each placeholder into `.*` and escape literal regex characters.
 */
export function normalizeTestNamePattern(name) {
  const raw = String(name);
  const placeholder = /%(?:[sdifjo#])|\$\w+/;
  if (!placeholder.test(raw)) {
    return raw;
  }
  return raw
    .split(/(%(?:[sdifjo#])|\$\w+)/g)
    .map((part) => (placeholder.test(part) ? ".*" : escapeRegExp(part)))
    .join("");
}

/** Build the isolated-copy runner command for a resolved test target. */
export function buildTestInvocation(target, { name = null } = {}) {
  if (target.kind === "frontend") {
    const args = [
      path.join(FRONTEND_DIR, "scripts", "run-vitest.mjs"),
      "run",
      "--reporter=dot",
      "--silent=passed-only",
      target.file,
    ];
    if (name) args.push("-t", normalizeTestNamePattern(name));
    return { command: process.execPath, args, cwdKey: "tempFrontend" };
  }
  if (target.kind === "rust") {
    const args = [
      "test",
      "--color",
      "never",
      "--offline",
      "-p",
      target.packageName,
      ...target.targetArgs,
    ];
    if (name) args.push(name);
    return { command: process.env.CARGO ?? "cargo", args, cwdKey: "tempAdlo" };
  }
  const args = ["--test", "--test-reporter=dot"];
  if (name) args.push("--test-name-pattern", escapeRegExp(name));
  args.push(target.file);
  return { command: process.execPath, args, cwdKey: "tempAdlo" };
}

/**
 * Parse `--revert-hunk <file>:<selector>` where selector is a 1-based hunk index
 * or a `start-end` new-file line range. The selector is matched from the right
 * so Windows drive letters (`C:\...`) stay part of the path.
 */
export function parseRevertHunkSpec(spec) {
  const match = /^(.+):(\d+)(?:-(\d+))?$/.exec(String(spec).trim());
  if (!match) {
    throw new Error(`invalid --revert-hunk "${spec}"; expected <file>:<hunkIndex|start-end>`);
  }
  const [, file, firstText, secondText] = match;
  if (firstText === undefined) {
    throw new Error(`invalid --revert-hunk "${spec}"; expected <file>:<hunkIndex|start-end>`);
  }
  if (secondText === undefined) {
    return { file, kind: "index", index: Number(firstText), raw: spec };
  }
  const start = Number(firstText);
  const end = Number(secondText);
  if (end < start) {
    throw new Error(`invalid --revert-hunk line range in "${spec}": end < start`);
  }
  return { file, kind: "range", start, end, raw: spec };
}

/** Parse `git diff -U0` hunks for one file. */
export function parseDiffHunks(diffText) {
  const hunks = [];
  let current = null;
  for (const raw of String(diffText ?? "").split(/\r?\n/)) {
    const header = /^@@ -(\d+)(?:,(\d+))? \+(\d+)(?:,(\d+))? @@/.exec(raw);
    if (header) {
      current = {
        index: hunks.length + 1,
        oldStart: Number(header[1]),
        oldCount: header[2] === undefined ? 1 : Number(header[2]),
        newStart: Number(header[3]),
        newCount: header[4] === undefined ? 1 : Number(header[4]),
        oldLines: [],
        newLines: [],
      };
      hunks.push(current);
      continue;
    }
    if (!current) continue;
    if (raw.startsWith("\\")) continue;
    if (raw.startsWith("-")) {
      current.oldLines.push(raw.slice(1));
    } else if (raw.startsWith("+")) {
      current.newLines.push(raw.slice(1));
    } else if (raw.startsWith(" ")) {
      current.oldLines.push(raw.slice(1));
      current.newLines.push(raw.slice(1));
    }
  }
  return hunks;
}

function hunkRange(hunk) {
  if (hunk.newCount <= 0) {
    return { start: hunk.newStart, end: hunk.newStart };
  }
  return { start: hunk.newStart, end: hunk.newStart + hunk.newCount - 1 };
}

/** `12-14` / `12` display of a new-file line range. */
export function formatLineRange(range) {
  return range.start === range.end ? String(range.start) : `${range.start}-${range.end}`;
}

/**
 * 回退计划的可读摘要。默认保留完整 label（含行范围与 hunk 号）；`concise`
 * 只列回退文件路径，超过 3 个时折叠为「前 3 个 等 N 个文件」，用于 ack 回填。
 */
export function formatRevertSummary(plan, { concise = false } = {}) {
  const entries = Array.isArray(plan) ? plan : [];
  if (!concise) {
    return entries.flatMap((entry) => entry?.labels ?? []).join("; ");
  }
  const files = [...new Set(entries.map((entry) => entry?.file).filter(Boolean))];
  if (files.length === 0) {
    return entries.flatMap((entry) => entry?.labels ?? []).join("; ");
  }
  if (files.length <= 3) {
    return files.join("; ");
  }
  return `${files.slice(0, 3).join("; ")} 等 ${files.length} 个文件`;
}

function splitTextLines(text) {
  const eol = text.includes("\r\n") ? "\r\n" : "\n";
  const endsWithNewline = text.endsWith("\n");
  const lines = text === "" ? [] : text.split(/\r?\n/);
  if (endsWithNewline && lines.length > 0 && lines.at(-1) === "") {
    lines.pop();
  }
  return { lines, eol, endsWithNewline };
}

function joinTextLines({ lines, eol, endsWithNewline }) {
  if (lines.length === 0) return "";
  return `${lines.join(eol)}${endsWithNewline ? eol : ""}`;
}

function normalizeLine(line) {
  return String(line).replace(/\r$/, "");
}

/**
 * Reverse-apply selected hunks to the working-tree text. Hunks are matched by
 * their new-file line numbers; a mismatch means the file changed after the
 * diff was read, and throws instead of writing a wrong result.
 */
export function revertHunksInText(currentText, hunks, selected) {
  const state = splitTextLines(currentText);
  const ordered = [...selected].sort((a, b) => b.hunk.newStart - a.hunk.newStart);
  const applied = [];
  for (const entry of ordered) {
    const { hunk } = entry;
    const startIndex = Math.max(0, hunk.newCount === 0 ? hunk.newStart : hunk.newStart - 1);
    const expected = hunk.newLines.map(normalizeLine);
    const actual = state.lines.slice(startIndex, startIndex + expected.length).map(normalizeLine);
    if (
      expected.length !== actual.length ||
      expected.some((line, index) => line !== actual[index])
    ) {
      throw new Error(
        `hunk #${hunk.index} (new lines ${formatLineRange(hunkRange(hunk))}) no longer matches the working file; regenerate the diff/snapshot and retry`,
      );
    }
    state.lines.splice(startIndex, expected.length, ...hunk.oldLines.map(normalizeLine));
    applied.push({ hunk, range: hunkRange(hunk) });
  }
  return { text: joinTextLines(state), applied };
}

function isUntracked(file) {
  return git(["ls-files", "--error-unmatch", "--", file]).status !== 0;
}

function baseFileBuffer(baseRef, file) {
  const result = git(["show", `${baseRef}:${file}`], { encoding: "buffer" });
  return result.status === 0 ? result.stdout : null;
}

function diffHunksForFile(baseRef, file) {
  if (isUntracked(file)) {
    if (!existsSync(path.join(REPO_ROOT, file))) return [];
    const text = readFileSync(path.join(REPO_ROOT, file), "utf8");
    const { lines } = splitTextLines(text);
    if (lines.length === 0) return [];
    const added = lines.map((line) => `+${line}`).join("\n");
    return parseDiffHunks(
      [`--- /dev/null`, `+++ b/${file}`, `@@ -0,0 +1,${lines.length} @@`, added].join("\n"),
    );
  }
  const result = git(["diff", "-U0", "--no-color", baseRef, "--", file]);
  if (result.status !== 0) {
    throw new Error(`git diff failed for ${file}: ${(result.stderr || "").trim()}`);
  }
  return parseDiffHunks(result.stdout);
}

function describeHunks(file, hunks) {
  if (hunks.length === 0) return `${file}: no hunks`;
  return hunks
    .map((hunk) => `${file}#${hunk.index} lines ${formatLineRange(hunkRange(hunk))}`)
    .join("; ");
}

/**
 * Resolve CLI revert options into per-file operations before copying anything.
 * Returns entries with `file`, `kind`, `hunks`/`selected`, and display ranges.
 */
export function resolveRevertPlan({ baseRef, revertFiles = [], revertHunks = [] }) {
  const wholeFiles = new Set(revertFiles.map((file) => toRepoRelative(file)));
  const hunkSpecs = revertHunks.map((raw) => parseRevertHunkSpec(raw));
  const entries = new Map();
  for (const file of wholeFiles) {
    const hunks = diffHunksForFile(baseRef, file);
    entries.set(file, {
      file,
      kind: "file",
      ranges: hunks.map(hunkRange),
      labels: [
        `${file} (whole file${hunks.length ? `, lines ${hunks.map((h) => formatLineRange(hunkRange(h))).join(", ")}` : ""})`,
      ],
    });
  }
  const byFile = new Map();
  for (const spec of hunkSpecs) {
    const file = toRepoRelative(spec.file);
    if (!byFile.has(file)) byFile.set(file, []);
    byFile.get(file).push(spec);
  }
  for (const [file, specs] of byFile) {
    if (entries.has(file)) {
      throw new Error(`cannot combine --revert and --revert-hunk for the same file: ${file}`);
    }
    if (!existsSync(path.join(REPO_ROOT, file))) {
      throw new Error(`--revert-hunk requires the working file to exist: ${file}`);
    }
    const hunks = diffHunksForFile(baseRef, file);
    const selectedMap = new Map();
    for (const spec of specs) {
      if (spec.kind === "index") {
        const hunk = hunks.find((candidate) => candidate.index === spec.index);
        if (!hunk) {
          throw new Error(
            `hunk #${spec.index} not found in ${file}; available: ${describeHunks(file, hunks)}`,
          );
        }
        selectedMap.set(hunk.index, hunk);
        continue;
      }
      const matches = hunks.filter((hunk) => {
        const range = hunkRange(hunk);
        return range.start <= spec.end && range.end >= spec.start;
      });
      if (matches.length === 0) {
        throw new Error(
          `no hunk overlaps lines ${spec.start}-${spec.end} in ${file}; available: ${describeHunks(file, hunks)}`,
        );
      }
      for (const hunk of matches) selectedMap.set(hunk.index, hunk);
    }
    const selected = [...selectedMap.values()].sort((a, b) => a.index - b.index);
    entries.set(file, {
      file,
      kind: "hunk",
      hunks,
      selected,
      ranges: selected.map(hunkRange),
      labels: selected.map(
        (hunk) => `${file}:${formatLineRange(hunkRange(hunk))} [hunk #${hunk.index}]`,
      ),
    });
  }
  return [...entries.values()];
}

function linkDirectory(target, linkPath) {
  symlinkSync(target, linkPath, process.platform === "win32" ? "junction" : "dir");
}

function removeLinkedDirectory(linkPath) {
  if (!existsSync(linkPath)) return;
  try {
    if (!lstatSync(linkPath).isSymbolicLink()) return;
    if (process.platform === "win32") {
      rmdirSync(linkPath);
    } else {
      unlinkSync(linkPath);
    }
  } catch {
    // Best effort: the isolated tree is removed recursively below.
  }
}

/**
 * Copy only the minimal working tree needed to run the test into a fresh temp
 * directory; link `node_modules` rather than copying it. Script tests only need
 * `adlo/scripts`; frontend tests also copy `adlo/frontend` and Tauri files.
 *
 * pnpm workspace symlinks inside `node_modules` are relative (`../../../node_modules/.pnpm/...`),
 * so the temp copy also links `tempAdlo/node_modules` -> real `adlo/node_modules`; without it
 * Vite cannot resolve packages such as `@testing-library/jest-dom/vitest` from the temp path.
 */
export function createIsolatedCopy(target, { tempRoot } = {}) {
  const root = tempRoot ?? mkdtempSync(path.join(tmpdir(), "adl-red-proof-"));
  const tempAdlo = path.join(root, "adlo");
  cpSync(path.join(ADLO_DIR, "scripts"), path.join(tempAdlo, "scripts"), {
    recursive: true,
    filter: (source) => path.basename(source) !== "node_modules",
  });
  const realAdloNodeModules = path.join(ADLO_DIR, "node_modules");
  if (existsSync(realAdloNodeModules)) {
    linkDirectory(realAdloNodeModules, path.join(tempAdlo, "node_modules"));
  }
  if (target.kind === "rust") {
    for (const name of ["Cargo.toml", "Cargo.lock", "rust-toolchain.toml", "clippy.toml"]) {
      const source = path.join(ADLO_DIR, name);
      if (existsSync(source)) cpSync(source, path.join(tempAdlo, name));
    }
    const cargoConfig = path.join(ADLO_DIR, ".cargo");
    if (existsSync(cargoConfig)) {
      cpSync(cargoConfig, path.join(tempAdlo, ".cargo"), { recursive: true });
    }
    cpSync(path.join(ADLO_DIR, "crates"), path.join(tempAdlo, "crates"), {
      recursive: true,
      filter: (source) => {
        const rel = path.relative(path.join(ADLO_DIR, "crates"), source).replace(/\\/g, "/");
        if (!rel) return true;
        return !["node_modules", "target", ".git"].includes(rel.split("/")[0]);
      },
    });
    const srcTauri = path.join(ADLO_DIR, "src-tauri");
    if (existsSync(srcTauri)) {
      cpSync(srcTauri, path.join(tempAdlo, "src-tauri"), {
        recursive: true,
        filter: (source) => {
          const rel = path.relative(srcTauri, source).replace(/\\/g, "/");
          if (!rel) return true;
          return !["binaries", "icons", "resources", "gen"].includes(rel.split("/")[0]);
        },
      });
    }
    return { root, tempAdlo, tempFrontend: null };
  }
  if (target.kind !== "frontend") {
    return { root, tempAdlo, tempFrontend: null };
  }
  const tempFrontend = path.join(tempAdlo, "frontend");
  cpSync(FRONTEND_DIR, tempFrontend, {
    recursive: true,
    filter: (source) => {
      const rel = path.relative(FRONTEND_DIR, source).replace(/\\/g, "/");
      if (!rel) return true;
      return !["node_modules", "dist", ".adl-cache", "prototype"].includes(rel.split("/")[0]);
    },
  });
  const realNodeModules = path.join(FRONTEND_DIR, "node_modules");
  if (existsSync(realNodeModules)) {
    linkDirectory(realNodeModules, path.join(tempFrontend, "node_modules"));
  }
  const tauriConfig = path.join(ADLO_DIR, "src-tauri", "tauri.conf.json");
  if (existsSync(tauriConfig)) {
    cpSync(tauriConfig, path.join(tempAdlo, "src-tauri", "tauri.conf.json"));
  }
  const capabilities = path.join(ADLO_DIR, "src-tauri", "capabilities");
  if (existsSync(capabilities)) {
    cpSync(capabilities, path.join(tempAdlo, "src-tauri", "capabilities"), { recursive: true });
  }
  return { root, tempAdlo, tempFrontend };
}

export function removeIsolatedCopy(copy) {
  if (!copy) return;
  removeLinkedDirectory(path.join(copy.root, "adlo", "node_modules"));
  if (copy.tempFrontend) {
    removeLinkedDirectory(path.join(copy.tempFrontend, "node_modules"));
  }
  rmSync(copy.root, { recursive: true, force: true });
}

/** Apply resolved revert operations to the isolated copy only. */
export function applyRevertPlan(copy, plan, baseRef) {
  for (const entry of plan) {
    const target = path.join(copy.root, entry.file);
    if (entry.kind === "file") {
      const baseBytes = baseFileBuffer(baseRef, entry.file);
      if (baseBytes === null) {
        rmSync(target, { force: true });
      } else {
        mkdirSync(path.dirname(target), { recursive: true });
        writeFileSync(target, baseBytes);
      }
      continue;
    }
    const currentText = readFileSync(target, "utf8");
    const result = revertHunksInText(
      currentText,
      entry.hunks,
      entry.selected.map((hunk) => ({ hunk })),
    );
    writeFileSync(target, result.text, "utf8");
  }
}

/**
 * A RED result requires an executed failing test. Collection/setup failures
 * (unresolved imports, `Tests no tests`, `No test found`) are tool errors and
 * do not count as regression protection.
 */
export function hasExecutedTestFailure(targetKind, status, output) {
  if (status === 0) return false;
  const text = String(output ?? "");
  if (/No test found/i.test(text)) return false;
  if (/Failed to resolve import|Failed to load url|Tests\s+no tests\b/i.test(text)) return false;
  if (targetKind === "frontend") {
    return /Tests\s+[^\r\n]*\b[1-9]\d*\s+failed\b/i.test(text);
  }
  if (targetKind === "rust") {
    return /test result:\s*FAILED/i.test(text) && /\b[1-9]\d*\s+failed\b/i.test(text);
  }
  return true;
}

export function runRedProof({
  test,
  reverts = [],
  revertHunks = [],
  base = "HEAD",
  name = null,
  timeoutMs = 180_000,
}) {
  const target = resolveTestTarget(test);
  const resolvedBase = git(["rev-parse", "--verify", `${base}^{commit}`]);
  if (resolvedBase.status !== 0) {
    throw new Error(`cannot resolve --base ${base}: ${(resolvedBase.stderr || "").trim()}`);
  }
  const baseRef = resolvedBase.stdout.trim();
  const plan = resolveRevertPlan({ baseRef, revertFiles: reverts, revertHunks });
  const copy = createIsolatedCopy(target);
  try {
    applyRevertPlan(copy, plan, baseRef);
    const invocation = buildTestInvocation(target, { name });
    const result = spawnSync(invocation.command, invocation.args, {
      cwd: copy[invocation.cwdKey],
      encoding: "utf8",
      maxBuffer: 32 * 1024 * 1024,
      timeout: timeoutMs,
      env: {
        ...process.env,
        ...(target.kind === "rust"
          ? {
              CARGO_TARGET_DIR: path.join(ADLO_DIR, "target"),
              CARGO_TERM_COLOR: "never",
            }
          : {}),
      },
    });
    const output = `${result.stdout ?? ""}${result.stderr ?? ""}`;
    return {
      testFile: target.file,
      target,
      base,
      baseRef,
      name,
      plan,
      revertFiles: plan.map((entry) => entry.file),
      status: result.status ?? 1,
      output,
      red: hasExecutedTestFailure(target.kind, result.status ?? 1, output),
    };
  } finally {
    removeIsolatedCopy(copy);
  }
}

function firstFailureLine(output) {
  const line = String(output)
    .split(/\r?\n/)
    .find((entry) => /FAIL|AssertionError|Error:|×|✖|failed/i.test(entry));
  return (line ?? "").trim().slice(0, 240);
}

function formatNameFilter(result) {
  if (!result.name) return "";
  if (result.target.kind === "frontend") return ` -t "${result.name}"`;
  if (result.target.kind === "rust") return ` ${result.name}`;
  return ` --test-name-pattern "${result.name}"`;
}

function main() {
  let options;
  try {
    options = parseArgs(process.argv.slice(2));
  } catch (error) {
    console.error(`[review:red-proof] ${error.message}`);
    process.exit(1);
  }
  if (options.help) {
    console.log(
      [
        "usage: node scripts/review-red-proof.mjs --test <test-file> (--revert <source-file> | --revert-hunk <file>:<hunk|start-end>)... [--name <substr>] [--base <ref>] [--timeout <ms>]",
        "       node scripts/review-red-proof.mjs --from-tests-ack <tests-ack-r1-revN.md> [--revert <file> | --revert-hunk <file>:<selector>] [--base <ref>] [--record-ack [--concise-ack]]",
        "  Runs a frontend vitest test (adlo/frontend/**), a node test file (adlo/scripts/**/*.test.mjs), or a Rust test (adlo/crates/** or adlo/src-tauri/**/*.rs)",
        "  in an isolated temp copy with selected source files/hunks reverted to --base (default HEAD); requires it to fail (RED). The live worktree is not modified.",
        "  --from-tests-ack batches every actionable test case in the ack (lines marked `manual-red-proof` are skipped for review-agent verification).",
        "  Without explicit revert flags, batch mode reverts non-test files from the same manifest scope.",
        "  --record-ack writes PASS evidence back into unchecked ack lines (manually checked lines are preserved).",
        "  --concise-ack limits recorded revert details to file paths (first 3 + total count when larger).",
      ].join("\n"),
    );
    return;
  }
  try {
    const activeJobs = activeLoggedJobs();
    if (activeJobs.length > 0) {
      const list = activeJobs.map((job) => `${job.name} (pid=${job.pid})`).join(", ");
      console.warn(
        `[review:red-proof] note: logged job(s) still running (${list}); isolated red-proof does not mutate the live worktree and can proceed.`,
      );
    }
    if (options.fromTestsAck) {
      const plan = buildBatchPlanFromAck({
        ackPath: resolveAckPath(options.fromTestsAck),
        explicitBase: options.baseExplicit ? options.base : null,
        reverts: options.reverts,
        revertHunks: options.revertHunks,
      });
      const manualCount = plan.manualSkipped.length;
      console.log(
        `[review:red-proof] batch ${plan.cases.length} case(s)${manualCount ? ` (+${manualCount} manual-red-proof skipped)` : ""} from ${path.relative(REPO_ROOT, plan.ackPath)} (base=${plan.base})`,
      );
      let passed = 0;
      let failed = 0;
      let errors = 0;
      const ackResults = [];
      for (const [index, item] of plan.cases.entries()) {
        const key = `${item.test}::${item.name}`;
        const prefix = `[${index + 1}/${plan.cases.length}]`;
        try {
          const result = runRedProof({
            test: item.test,
            reverts: item.reverts,
            revertHunks: item.revertHunks,
            base: item.base,
            name: item.name,
            timeoutMs: options.timeoutMs,
          });
          const reverted = formatRevertSummary(result.plan, { concise: options.conciseAck });
          const nameFilter = formatNameFilter(result);
          if (result.red) {
            passed += 1;
            const failure = firstFailureLine(result.output);
            ackResults.push({
              key,
              passed: true,
              evidence: `实测隔离回退 ${reverted} 后失败（exit=${result.status}）${failure ? `：${failure}` : ""}`,
            });
            console.log(
              `${prefix} PASS: ${result.testFile}${nameFilter} after isolated revert (${result.base}) of ${reverted} failed (exit=${result.status})${failure ? `: ${failure}` : ""}`,
            );
          } else {
            failed += 1;
            ackResults.push({ key, passed: false });
            console.log(
              `${prefix} FAIL: ${result.testFile}${nameFilter} still passed after isolated revert (${result.base}) of ${reverted}; no regression protection`,
            );
            console.log(result.output.trim().slice(-2000));
          }
        } catch (error) {
          errors += 1;
          ackResults.push({ key, passed: false });
          console.log(`${prefix} ERROR: ${item.test} -t "${item.name}": ${error.message}`);
        }
      }
      if (options.recordAck) {
        const recorded = recordAckEvidence(readFileSync(plan.ackPath, "utf8"), ackResults);
        if (recorded.written > 0) {
          writeFileSync(plan.ackPath, recorded.text, "utf8");
        }
        console.log(
          `[review:red-proof] recorded ${recorded.written} ack line(s) in ${path.relative(REPO_ROOT, plan.ackPath)}`,
        );
      }
      console.log(
        `[review:red-proof] batch summary: ${passed} PASS, ${failed} FAIL, ${errors} ERROR${manualCount ? `, ${manualCount} manual-skipped` : ""} (base=${plan.base})`,
      );
      if (failed > 0 || errors > 0) {
        process.exitCode = 1;
      }
      return;
    }
    const result = runRedProof({
      test: options.test,
      reverts: options.reverts,
      revertHunks: options.revertHunks,
      base: options.base,
      name: options.name,
      timeoutMs: options.timeoutMs,
    });
    const reverted = result.plan.flatMap((entry) => entry.labels).join("; ");
    const nameFilter = formatNameFilter(result);
    if (result.red) {
      const failure = firstFailureLine(result.output);
      console.log(
        `[review:red-proof] PASS: isolated revert (${result.base}) of ${reverted} made ${result.testFile}` +
          `${nameFilter} fail (exit=${result.status})${failure ? `: ${failure}` : ""}`,
      );
      return;
    }
    console.log(
      `[review:red-proof] FAIL: ${result.testFile}${nameFilter} did not fail a test assertion after isolated revert (${result.base}) of ${reverted} (passed or tests did not execute); no regression protection`,
    );
    console.log(result.output.trim().slice(-2000));
    process.exitCode = 1;
  } catch (error) {
    console.error(`[review:red-proof] ERROR: ${error.message}`);
    process.exitCode = 1;
  }
}

const isMain =
  Boolean(process.argv[1]) &&
  path.resolve(process.argv[1]).toLowerCase() === SCRIPT_PATH.toLowerCase();
if (isMain) {
  main();
}
