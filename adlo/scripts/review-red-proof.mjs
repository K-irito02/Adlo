#!/usr/bin/env node
/**
 * Red-proof helper for root-cause-to-close P4 tests-ack: temporarily revert
 * selected source file(s) to a base ref, run one frontend test (optionally
 * filtered by name), require it to FAIL, then restore the working tree.
 *
 * Usage:
 *   node scripts/review-red-proof.mjs --test <test-file> --revert <source-file> [options]
 *   pnpm --dir adlo run review:red-proof -- --test src/app/.../a.test.ts \
 *     --revert adlo/frontend/src/app/.../a.ts --name "test title substring"
 *
 * Options:
 *   --base <ref>     base revision to revert source files to (default HEAD)
 *   --name <text>    vitest -t filter (test title substring)
 *   --timeout <ms>   test timeout (default 180000)
 *   --help
 */
import { spawnSync } from "node:child_process";
import { existsSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import path from "node:path";
import process from "node:process";
import { fileURLToPath } from "node:url";
import { activeLoggedJobs } from "./run-logged.mjs";
import { acquireRedProofLock } from "./worktree-lock.mjs";

const SCRIPT_PATH = fileURLToPath(import.meta.url);
const ADLO_DIR = path.resolve(path.dirname(SCRIPT_PATH), "..");
const REPO_ROOT = path.resolve(ADLO_DIR, "..");
const FRONTEND_DIR = path.join(ADLO_DIR, "frontend");

export function parseArgs(argv) {
  const options = {
    help: false,
    test: null,
    reverts: [],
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
  if (options.reverts.length === 0)
    throw new Error("at least one --revert <source-file> is required");
  return options;
}

function git(args, options = {}) {
  return spawnSync("git", ["-C", REPO_ROOT, ...args], {
    encoding: options.encoding ?? "utf8",
    maxBuffer: 32 * 1024 * 1024,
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

function resolveFrontendTest(input) {
  const absolute = toRepoRelative(input);
  const frontendPrefix = `${path.relative(REPO_ROOT, FRONTEND_DIR).replace(/\\/g, "/")}/`;
  if (!absolute.startsWith(frontendPrefix)) {
    throw new Error(`review:red-proof only supports frontend tests under adlo/frontend/: ${input}`);
  }
  return absolute.slice(frontendPrefix.length);
}

/** Revert files to base, returning a restore function that writes back the saved bytes. */
export function revertFilesToBase({ base, files }) {
  const backups = [];
  try {
    for (const file of files) {
      const absolute = path.join(REPO_ROOT, file);
      const existed = existsSync(absolute);
      const backup = existed ? readFileSync(absolute) : null;
      backups.push({ absolute, existed, backup });
      const baseVersion = git(["show", `${base}:${file}`], { encoding: "buffer" });
      if (baseVersion.status === 0) {
        writeFileSync(absolute, baseVersion.stdout);
      } else {
        // New in the working tree: absence from base is the base state.
        if (existed) rmSync(absolute, { force: true });
      }
    }
  } catch (error) {
    restore(backups);
    throw error;
  }
  return () => restore(backups);
}

function restore(backups) {
  for (const entry of backups.reverse()) {
    if (entry.existed) {
      writeFileSync(entry.absolute, entry.backup);
    } else {
      rmSync(entry.absolute, { force: true });
    }
  }
}

export function runRedProof({ test, reverts, base = "HEAD", name = null, timeoutMs = 180_000 }) {
  const testFile = resolveFrontendTest(test);
  const revertFiles = reverts.map((file) => toRepoRelative(file));
  const resolvedBase = git(["rev-parse", "--verify", `${base}^{commit}`]);
  if (resolvedBase.status !== 0) {
    throw new Error(`cannot resolve --base ${base}: ${(resolvedBase.stderr || "").trim()}`);
  }
  const restoreFiles = revertFilesToBase({ base, files: revertFiles });
  try {
    const args = [
      "scripts/run-vitest.mjs",
      "run",
      "--reporter=dot",
      "--silent=passed-only",
      testFile,
    ];
    if (name) {
      args.push("-t", name);
    }
    const result = spawnSync(process.execPath, args, {
      cwd: FRONTEND_DIR,
      encoding: "utf8",
      maxBuffer: 16 * 1024 * 1024,
      timeout: timeoutMs,
      env: { ...process.env, ADL_RED_PROOF_LOCK_BYPASS: "1" },
    });
    const output = `${result.stdout ?? ""}${result.stderr ?? ""}`;
    return {
      testFile,
      revertFiles,
      base,
      name,
      status: result.status ?? 1,
      output,
      red: (result.status ?? 1) !== 0 && !/No test found/i.test(output),
    };
  } finally {
    restoreFiles();
  }
}

function firstFailureLine(output) {
  const line = String(output)
    .split(/\r?\n/)
    .find((entry) => /FAIL|AssertionError|Error:|×|failed/i.test(entry));
  return (line ?? "").trim().slice(0, 240);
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
        "usage: node scripts/review-red-proof.mjs --test <test-file> --revert <source-file> [--revert ...] [--name <substr>] [--base <ref>] [--timeout <ms>]",
        "  Temporarily reverts source files to --base (default HEAD), runs the single frontend test, requires it to fail (RED), then restores the files.",
      ].join("\n"),
    );
    return;
  }
  let releaseLock = null;
  try {
    const activeJobs = activeLoggedJobs();
    if (activeJobs.length > 0) {
      const list = activeJobs.map((job) => `${job.name} (pid=${job.pid})`).join(", ");
      throw new Error(
        `logged gate/test is still running: ${list}; wait for it first: pnpm run wait:logged -- --name ${activeJobs[0].name}`,
      );
    }
    releaseLock = acquireRedProofLock({
      test: options.test,
      reverts: options.reverts,
      name: options.name,
    });
    const result = runRedProof({
      test: options.test,
      reverts: options.reverts,
      base: options.base,
      name: options.name,
      timeoutMs: options.timeoutMs,
    });
    if (result.red) {
      const failure = firstFailureLine(result.output);
      console.log(
        `[review:red-proof] PASS: reverting ${result.revertFiles.join(", ")} to ${result.base} made ${result.testFile}` +
          `${result.name ? ` -t "${result.name}"` : ""} fail (exit=${result.status})${failure ? `: ${failure}` : ""}`,
      );
      return;
    }
    console.log(
      `[review:red-proof] FAIL: ${result.testFile}${result.name ? ` -t "${result.name}"` : ""} still passed after reverting ${result.revertFiles.join(", ")}; no regression protection`,
    );
    console.log(result.output.trim().slice(-2000));
    process.exitCode = 1;
  } catch (error) {
    console.error(`[review:red-proof] ERROR: ${error.message}`);
    process.exitCode = 1;
  } finally {
    releaseLock?.();
  }
}

const isMain =
  Boolean(process.argv[1]) &&
  path.resolve(process.argv[1]).toLowerCase() === SCRIPT_PATH.toLowerCase();
if (isMain) {
  main();
}
