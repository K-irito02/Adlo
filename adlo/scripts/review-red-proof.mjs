#!/usr/bin/env node
/**
 * Red-proof helper for root-cause-to-close P4 tests-ack: runs one frontend test
 * against an isolated copy of `adlo/frontend` where selected source files (or
 * selected diff hunks) are reverted to a base ref. The live worktree is not
 * mutated, so other tests / gates can run concurrently.
 *
 * Usage:
 *   node scripts/review-red-proof.mjs --test <test-file> --revert <source-file> [options]
 *   node scripts/review-red-proof.mjs --test <test-file> --revert-hunk <file>:<hunk|start-end> [options]
 *   pnpm --dir adlo run review:red-proof -- --test src/app/.../a.test.ts \
 *     --revert-hunk adlo/frontend/src/app/.../a.ts:2 --name "test title substring"
 *
 * Revert selectors:
 *   --revert <file>                         whole file back to --base
 *   --revert-hunk <file>:<N>                one 1-based hunk from `git diff -U0 --base`
 *   --revert-hunk <file>:<start>-<end>      every hunk overlapping that new-file line range
 *
 * Options:
 *   --base <ref>     base revision for reverted sources (default HEAD)
 *   --name <text>    vitest -t filter (test title substring)
 *   --timeout <ms>   test timeout (default 180000)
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
    name: null,
    timeoutMs: 180_000,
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
    } else if (arg === "--name") {
      options.name = next();
    } else if (arg === "--timeout") {
      const value = Number(next());
      if (!Number.isFinite(value) || value <= 0) throw new Error("--timeout must be positive ms");
      options.timeoutMs = value;
    } else {
      throw new Error(`unknown argument: ${arg}`);
    }
  }
  if (options.help) return options;
  if (!options.test) throw new Error("--test is required");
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
  throw new Error(
    `review:red-proof supports frontend tests under adlo/frontend/ and node test files under adlo/scripts/: ${input}`,
  );
}

function escapeRegExp(value) {
  return String(value).replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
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
    if (name) args.push("-t", name);
    return { command: process.execPath, args, cwdKey: "tempFrontend" };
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
      env: { ...process.env },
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
        "  Runs a frontend vitest test (adlo/frontend/**) or a node test file (adlo/scripts/**/*.test.mjs) in an isolated temp copy",
        "  with selected source files/hunks reverted to --base (default HEAD); requires it to fail (RED). The live worktree is not modified.",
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
