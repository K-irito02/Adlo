/**
 * Shared git scope rules for diff-based gate scripts.
 *
 * Every gate used to carry its own copy of hook-env cleanup, repo-root lookup,
 * base-ref fallback and added-line parsing. This module owns those rules:
 *
 * - `createGit(repoRoot)` runs `git -C <repoRoot> -c core.quotepath=false ...`
 *   with a cleaned environment (hook-injected `GIT_*` variables removed) and a
 *   large `maxBuffer`, so pre-commit / pre-push cannot silently point git at
 *   another worktree/index or quote non-ASCII paths.
 * - Default base policy: explicit refs are verified and used verbatim;
 *   `merge-base` / `auto` / omitted resolve to `merge-base` with `origin/HEAD`,
 *   then `origin/main`, and fall back to `HEAD` (callers keep their own
 *   empty-changed guard for that fallback).
 * - `changedFiles` returns tracked diff outputs plus untracked files, all
 *   relative to the repository root and safe for non-ASCII paths.
 * - `parseAddedLines` is the one parser for `git diff -U0` additions.
 * - `parseBaseArg` parses `--base <ref>` / `--base=<ref>` for single-option
 *   diff gates, returning `null` when absent and throwing on bad arguments.
 * - `parseBaseCli` extends the same `--base` rules with declared boolean flags
 *   and help aliases; `parseBaseArg` stays the single-option façade.
 */
import { spawnSync } from "node:child_process";
import { existsSync } from "node:fs";
import path from "node:path";

const DEFAULT_MAX_BUFFER = 64 * 1024 * 1024;

/** Strip hook-injected `GIT_*` overrides while preserving the rest of env. */
export function cleanGitEnv(env = process.env) {
  const cleaned = { ...env };
  for (const key of Object.keys(cleaned)) {
    if (key.startsWith("GIT_")) {
      delete cleaned[key];
    }
  }
  return cleaned;
}

/** Find the repository root by walking up to `.git` (a directory or worktree file). */
export function resolveRepoRoot(start = process.cwd()) {
  let dir = path.resolve(start);
  for (;;) {
    if (existsSync(path.join(dir, ".git"))) {
      return dir;
    }
    const parent = path.dirname(dir);
    if (parent === dir) {
      return null;
    }
    dir = parent;
  }
}

function defaultRunner(args, options) {
  return spawnSync("git", args, options);
}

/**
 * Create a git runner bound to `repoRoot`.
 *
 * Returns `git(args, { optional, trim })` → stdout string. On a non-zero exit
 * it throws unless `optional` is true (then it returns `null`). `trim` is true
 * by default; pass `{ trim: false }` for raw diffs.
 *
 * `runner` is injectable for pure tests and receives `(args, spawnOptions)`
 * with the same shape as `spawnSync`.
 */
export function createGit(
  repoRoot,
  { runner = defaultRunner, env = process.env, maxBuffer = DEFAULT_MAX_BUFFER } = {},
) {
  if (!repoRoot) {
    throw new Error("createGit requires repoRoot");
  }
  const spawnOptions = {
    encoding: "utf8",
    env: cleanGitEnv(env),
    maxBuffer,
    stdio: ["ignore", "pipe", "pipe"],
  };
  return (args, { optional = false, trim = true } = {}) => {
    const fullArgs = ["-C", repoRoot, "-c", "core.quotepath=false", ...args];
    const result = runner(fullArgs, spawnOptions);
    if (result.error || result.status !== 0) {
      if (optional) {
        return null;
      }
      const detail = (result.error?.message || result.stderr || "").trim();
      throw new Error(`git ${args.join(" ")} failed${detail ? `: ${detail}` : ""}`);
    }
    const stdout = typeof result.stdout === "string" ? result.stdout : String(result.stdout ?? "");
    return trim ? stdout.trim() : stdout;
  };
}

/**
 * Parse a diff gate's `--base` argument plus declared boolean flags and help aliases.
 *
 * Returns `{ base, flags, help }`: `base` is `null` when absent; `flags` holds a
 * boolean per key in `booleans` (mapping result key to its accepted token, e.g.
 * `{ verbose: "--verbose" }`); `help` is true when a token from `help` (e.g.
 * `["-h", "--help"]`) appears. Tokens are scanned left to right and the last
 * `--base` wins. A missing ref value (including empty `--base=`), a following
 * `--flag` where a ref belongs, or any unknown token throws an `Error`.
 */
export function parseBaseCli(argv, { booleans = {}, help = [] } = {}) {
  const flags = {};
  const flagByToken = new Map();
  for (const [key, token] of Object.entries(booleans)) {
    flags[key] = false;
    flagByToken.set(token, key);
  }
  const helpTokens = new Set(help);
  let base = null;
  let helpRequested = false;
  for (let index = 0; index < argv.length; index += 1) {
    const arg = argv[index];
    if (arg === "--base") {
      const value = argv[index + 1];
      if (!value || value.startsWith("--")) {
        throw new Error("--base needs a ref (e.g. --base HEAD)");
      }
      base = value;
      index += 1;
    } else if (arg.startsWith("--base=")) {
      const value = arg.slice("--base=".length);
      if (!value) {
        throw new Error("--base needs a ref (e.g. --base HEAD)");
      }
      base = value;
    } else if (flagByToken.has(arg)) {
      flags[flagByToken.get(arg)] = true;
    } else if (helpTokens.has(arg)) {
      helpRequested = true;
    } else {
      throw new Error(`unknown argument: ${arg}`);
    }
  }
  return { base, flags, help: helpRequested };
}

/**
 * Parse a diff gate's `--base <ref>` / `--base=<ref>` CLI argument.
 *
 * Absent `--base` returns `null`. Missing values and unknown arguments throw
 * through `parseBaseCli`.
 */
export function parseBaseArg(argv) {
  return parseBaseCli(argv).base;
}

/**
 * Resolve a base ref under the shared default policy.
 *
 * - explicit concrete ref → verify and use it as given;
 * - `merge-base` / `auto` / omitted → merge-base with `origin/HEAD`, then
 *   `origin/main`; if neither exists, fall back to `HEAD` and mark
 *   `fallback: "HEAD"` so callers can warn or guard empty scopes.
 */
export function resolveBase(git, explicit = null) {
  if (explicit && explicit !== "merge-base" && explicit !== "auto") {
    git(["rev-parse", "--verify", explicit]);
    return { base: explicit, fallback: null };
  }
  for (const ref of ["origin/HEAD", "origin/main"]) {
    const mergeBase = git(["merge-base", ref, "HEAD"], { optional: true });
    if (mergeBase) {
      return { base: mergeBase, fallback: null };
    }
  }
  return { base: "HEAD", fallback: "HEAD" };
}

function splitLines(text) {
  return String(text ?? "")
    .split(/\r?\n/)
    .map((line) => line.trim())
    .filter(Boolean);
}

function normalizeGitPath(file) {
  return String(file ?? "").replace(/\\/g, "/");
}

/** Parse `git diff --name-status -z` into `path → { code, marker }` records. */
function parseNameStatusEntries(raw) {
  const entries = new Map();
  const tokens = String(raw ?? "").split("\0");
  for (let index = 0; index < tokens.length; ) {
    const status = tokens[index];
    index += 1;
    if (!status) {
      continue;
    }
    let file;
    if (status.startsWith("R") || status.startsWith("C")) {
      index += 1; // old path
      file = tokens[index];
      index += 1;
    } else {
      file = tokens[index];
      index += 1;
    }
    if (!file) {
      continue;
    }
    entries.set(normalizeGitPath(file), {
      code: status.charAt(0),
      marker: status.startsWith("D") ? "<deleted>" : null,
    });
  }
  return entries;
}

/**
 * Collect tracked changes vs `base` plus untracked non-ignored files.
 * Returned paths are repository-root relative.
 *
 * 默认（未传 `detailed`）保持原口径：`git diff --name-only --diff-filter=<diffFilter>`
 * 与逐行未跟踪列表，返回 `{ tracked, untracked, files }`。
 * 传 `{ detailed: true }` 时改用一次 `--name-status -z --diff-filter=ACMRD` 查询，
 * 额外返回 `statusEntries: Map<repo-relative path, null | '<deleted>'>`（含删除项，
 * 供缓存摘要使用）；`diffFilter` 仍只过滤 `tracked` / `files`。
 */
export function changedFiles(git, base, { diffFilter = "ACMR", detailed = false } = {}) {
  if (!detailed) {
    const trackedArgs = ["diff", "--name-only"];
    if (diffFilter) {
      trackedArgs.push(`--diff-filter=${diffFilter}`);
    }
    trackedArgs.push(base);
    const tracked = splitLines(git(trackedArgs));
    const untracked = splitLines(
      git(["ls-files", "--others", "--exclude-standard", "--full-name"]),
    );
    const files = [...new Set([...tracked, ...untracked])];
    return { tracked, untracked, files };
  }
  const allowedStatuses = diffFilter ? new Set(diffFilter) : null;
  const rawStatus = git(["diff", "--name-status", "-z", "--diff-filter=ACMRD", base], {
    trim: false,
  });
  const statusEntries = new Map();
  const tracked = [];
  const seenTracked = new Set();
  for (const [file, entry] of parseNameStatusEntries(rawStatus)) {
    statusEntries.set(file, entry.marker);
    if (allowedStatuses && !allowedStatuses.has(entry.code)) {
      continue;
    }
    if (!seenTracked.has(file)) {
      seenTracked.add(file);
      tracked.push(file);
    }
  }
  const rawUntracked = git(["ls-files", "--others", "--exclude-standard", "--full-name", "-z"], {
    trim: false,
  });
  const untracked = [];
  const seenUntracked = new Set();
  for (const token of String(rawUntracked ?? "").split("\0")) {
    if (!token) {
      continue;
    }
    const file = normalizeGitPath(token);
    if (!seenUntracked.has(file)) {
      seenUntracked.add(file);
      untracked.push(file);
    }
    if (!statusEntries.has(file)) {
      statusEntries.set(file, null);
    }
  }
  const files = [...new Set([...tracked, ...untracked])];
  return { tracked, untracked, files, statusEntries };
}

/** Parse `git diff -U0` output into `{ line, text }` additions in the new file. */
export function parseAddedLines(diffText) {
  const lines = [];
  let newLine = 0;
  for (const raw of String(diffText ?? "").split(/\r?\n/)) {
    const hunk = /^@@ -\d+(?:,\d+)? \+(\d+)(?:,\d+)? @@/.exec(raw);
    if (hunk) {
      newLine = Number(hunk[1]);
      continue;
    }
    if (raw.startsWith("+++") || raw.startsWith("---") || raw.startsWith("\\")) {
      continue;
    }
    if (raw.startsWith("+")) {
      lines.push({ line: newLine, text: raw.slice(1) });
      newLine += 1;
    } else if (raw.startsWith(" ")) {
      newLine += 1;
    }
  }
  return lines;
}
