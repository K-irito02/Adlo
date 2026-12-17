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
 * Parse a diff gate's `--base <ref>` / `--base=<ref>` CLI argument.
 *
 * Absent `--base` returns `null`. A missing ref value (including empty
 * `--base=`), a following `--flag` where a ref belongs, or any unknown
 * argument throws an `Error` so gates fail loudly instead of falling back
 * to the default range.
 */
export function parseBaseArg(argv) {
  let base = null;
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
    } else {
      throw new Error(`unknown argument: ${arg}`);
    }
  }
  return base;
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

/**
 * Collect tracked changes vs `base` (default diff-filter `ACMR`) plus untracked
 * non-ignored files. Returned paths are repository-root relative.
 */
export function changedFiles(git, base, { diffFilter = "ACMR" } = {}) {
  const trackedArgs = ["diff", "--name-only"];
  if (diffFilter) {
    trackedArgs.push(`--diff-filter=${diffFilter}`);
  }
  trackedArgs.push(base);
  const tracked = splitLines(git(trackedArgs));
  const untracked = splitLines(git(["ls-files", "--others", "--exclude-standard", "--full-name"]));
  const files = [...new Set([...tracked, ...untracked])];
  return { tracked, untracked, files };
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
