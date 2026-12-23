#!/usr/bin/env node
/**
 * P6 清理的集中入口（Node 实现，避免 PowerShell 递归命令被 harness 拦截或编码出错）：
 * - 两处 `.adl-logs/`：删除超 7 天文件与 `debug-logs*`；`adlo/.adl-logs/` 保留最新
 *   一份 `adl-server-logs*.txt` 供 retro / 收尾排查复核 ERROR，其余 server 日志删除；
 * - 根 `test-artifacts/`：删除超 3 天临时文件；
 * - 仓库内 `.playwright-cli/`（根 / adlo / frontend）整目录删除；
 * - 可选 `--temp-dir <dir> --temp-prefix <prefix>`：只删该目录中指定前缀的本次探针产物。
 *
 * 默认 dry-run，仅打印将删除项；加 `--apply` 才执行。删除前过滤被 git 跟踪的文件。
 *
 * 用法：
 *   node adlo/scripts/cleanup-retro-artifacts.mjs [--apply] [--repo <dir>]
 *     [--temp-dir <dir>] [--temp-prefix <prefix>]...
 */
import { spawnSync } from "node:child_process";
import { existsSync, lstatSync, readdirSync, rmSync, statSync, unlinkSync } from "node:fs";
import path from "node:path";
import process from "node:process";
import { fileURLToPath } from "node:url";

const SCRIPT_PATH = fileURLToPath(import.meta.url);
const DEFAULT_REPO_ROOT = path.resolve(path.dirname(SCRIPT_PATH), "..", "..");
const DAY_MS = 24 * 60 * 60 * 1000;
const LOG_RETENTION_DAYS = 7;
const TEST_ARTIFACT_RETENTION_DAYS = 3;

export function parseArgs(argv) {
  const options = {
    apply: false,
    repoRoot: DEFAULT_REPO_ROOT,
    tempDir: null,
    tempPrefixes: [],
    help: false,
  };
  for (let index = 0; index < argv.length; index += 1) {
    const arg = argv[index];
    const next = () => {
      const value = argv[index + 1];
      if (value === undefined) throw new Error(`missing value for ${arg}`);
      index += 1;
      return value;
    };
    if (arg === "--apply") options.apply = true;
    else if (arg === "--help" || arg === "-h") options.help = true;
    else if (arg === "--repo") options.repoRoot = path.resolve(next());
    else if (arg === "--temp-dir") options.tempDir = path.resolve(next());
    else if (arg === "--temp-prefix") options.tempPrefixes.push(next());
    else throw new Error(`unknown argument: ${arg}`);
  }
  return options;
}

function walkFiles(dir, out = []) {
  let entries;
  try {
    entries = readdirSync(dir, { withFileTypes: true });
  } catch {
    return out;
  }
  for (const entry of entries) {
    const full = path.join(dir, entry.name);
    let stat;
    try {
      stat = lstatSync(full);
    } catch {
      continue;
    }
    if (stat.isSymbolicLink()) continue;
    if (stat.isDirectory()) walkFiles(full, out);
    else if (stat.isFile()) out.push({ path: full, mtimeMs: stat.mtimeMs });
  }
  return out;
}

function gitTrackedSet(repoRoot) {
  const result = spawnSync("git", ["-C", repoRoot, "ls-files", "-z"], {
    encoding: "utf8",
    maxBuffer: 64 * 1024 * 1024,
  });
  if (result.status !== 0) return new Set();
  return new Set(
    String(result.stdout ?? "")
      .split("\0")
      .filter(Boolean)
      .map((file) => file.replace(/\\/g, "/")),
  );
}

function removeEmptyDirs(dir) {
  let entries;
  try {
    entries = readdirSync(dir, { withFileTypes: true });
  } catch {
    return;
  }
  for (const entry of entries) {
    if (entry.isDirectory()) removeEmptyDirs(path.join(dir, entry.name));
  }
  try {
    if (readdirSync(dir).length === 0) rmSync(dir, { recursive: false, force: true });
  } catch {
    // 目录可能已被并发清理
  }
}

/**
 * Compute + (when apply) perform cleanup. Exported for unit tests.
 */
export function cleanupRetroArtifacts({
  repoRoot,
  apply = false,
  tempDir = null,
  tempPrefixes = [],
  now = new Date(),
  logRetentionDays = LOG_RETENTION_DAYS,
  testArtifactRetentionDays = TEST_ARTIFACT_RETENTION_DAYS,
} = {}) {
  const root = path.resolve(repoRoot);
  const tracked = gitTrackedSet(root);
  const remove = [];
  const skippedTracked = [];
  let keptServerLog = null;
  const logCutoff = now.getTime() - logRetentionDays * DAY_MS;
  const artifactCutoff = now.getTime() - testArtifactRetentionDays * DAY_MS;

  const scheduleFile = (absolute, reason) => {
    const relative = path.relative(root, absolute).replace(/\\/g, "/");
    if (tracked.has(relative)) {
      skippedTracked.push(relative);
      return;
    }
    remove.push({ path: absolute, relative: relative || absolute, kind: "file", reason });
  };

  const logRoots = [path.join(root, ".adl-logs"), path.join(root, "adlo", ".adl-logs")];
  for (const logDir of logRoots) {
    if (!existsSync(logDir)) continue;
    let entries;
    try {
      entries = readdirSync(logDir, { withFileTypes: true });
    } catch {
      continue;
    }
    const serverLogs = entries
      .filter((entry) => entry.isFile() && /^adl-server-logs.*\.txt$/i.test(entry.name))
      .map((entry) => {
        const absolute = path.join(logDir, entry.name);
        let mtimeMs = 0;
        try {
          mtimeMs = statSync(absolute).mtimeMs;
        } catch {
          // 忽略刚被删除的文件
        }
        return { name: entry.name, absolute, mtimeMs };
      })
      .sort((a, b) => b.mtimeMs - a.mtimeMs || b.name.localeCompare(a.name));
    const isAdloLogDir = logDir === path.join(root, "adlo", ".adl-logs");
    if (isAdloLogDir && serverLogs.length > 0) {
      keptServerLog = path.relative(root, serverLogs[0].absolute).replace(/\\/g, "/");
    }
    for (const entry of entries) {
      if (!entry.isFile()) continue;
      const absolute = path.join(logDir, entry.name);
      let stat;
      try {
        stat = statSync(absolute);
      } catch {
        continue;
      }
      const isDebug = /^debug-logs.*\.txt$/i.test(entry.name);
      const isServer = /^adl-server-logs.*\.txt$/i.test(entry.name);
      if (
        isAdloLogDir &&
        isServer &&
        path.relative(root, absolute).replace(/\\/g, "/") === keptServerLog
      ) {
        continue;
      }
      if (isAdloLogDir && isServer) {
        scheduleFile(absolute, "older adl-server session log (latest kept)");
      } else if (isDebug) {
        scheduleFile(absolute, "debug log residue");
      } else if (stat.mtimeMs < logCutoff) {
        scheduleFile(absolute, `log older than ${logRetentionDays} days`);
      }
    }
  }

  const testArtifactsDir = path.join(root, "test-artifacts");
  if (existsSync(testArtifactsDir)) {
    for (const file of walkFiles(testArtifactsDir)) {
      if (file.mtimeMs < artifactCutoff) {
        scheduleFile(file.path, `test artifact older than ${testArtifactRetentionDays} days`);
      }
    }
  }

  const deleteDirs = [];
  for (const relativeDir of [
    ".playwright-cli",
    "adlo/.playwright-cli",
    "adlo/frontend/.playwright-cli",
  ]) {
    const absolute = path.join(root, relativeDir);
    if (!existsSync(absolute)) continue;
    if (tracked.has(relativeDir)) {
      skippedTracked.push(relativeDir);
      continue;
    }
    deleteDirs.push({
      path: absolute,
      relative: relativeDir,
      kind: "dir",
      reason: "playwright-cli session dir",
    });
  }

  const tempEntries = [];
  if (tempDir && tempPrefixes.length > 0 && existsSync(tempDir)) {
    let entries = [];
    try {
      entries = readdirSync(tempDir);
    } catch {
      entries = [];
    }
    for (const name of entries) {
      if (!tempPrefixes.some((prefix) => name.startsWith(prefix))) continue;
      const absolute = path.join(tempDir, name);
      let stat;
      try {
        stat = lstatSync(absolute);
      } catch {
        continue;
      }
      tempEntries.push({
        path: absolute,
        relative: absolute,
        kind: stat.isDirectory() && !stat.isSymbolicLink() ? "temp-dir" : "temp-file",
        reason: "temp probe artifact (explicit prefix)",
      });
    }
  }

  const actions = [...remove, ...deleteDirs, ...tempEntries];
  const errors = [];
  if (apply) {
    for (const action of actions) {
      try {
        if (action.kind === "file" || action.kind === "temp-file") {
          unlinkSync(action.path);
        } else if (action.kind === "dir" || action.kind === "temp-dir") {
          rmSync(action.path, { recursive: true, force: true });
        }
      } catch (error) {
        errors.push({ path: action.relative, error: error.message });
      }
    }
    if (existsSync(testArtifactsDir)) removeEmptyDirs(testArtifactsDir);
  }

  return {
    apply,
    actions,
    removed: apply ? actions.length - errors.length : 0,
    keptServerLog,
    skippedTracked,
    errors,
  };
}

function main() {
  let options;
  try {
    options = parseArgs(process.argv.slice(2));
  } catch (error) {
    console.error(`[cleanup-retro] ${error.message}`);
    process.exit(1);
  }
  if (options.help) {
    console.log(
      "usage: node adlo/scripts/cleanup-retro-artifacts.mjs [--apply] [--repo <dir>] [--temp-dir <dir> --temp-prefix <prefix>]...",
    );
    return;
  }
  const result = cleanupRetroArtifacts({
    repoRoot: options.repoRoot,
    apply: options.apply,
    tempDir: options.tempDir,
    tempPrefixes: options.tempPrefixes,
  });
  const verb = result.apply ? "removed" : "would remove";
  console.log(
    `[cleanup-retro] ${result.apply ? "APPLIED" : "DRY-RUN"}: ${verb} ${result.actions.length} item(s); kept latest server log: ${result.keptServerLog ?? "(none)"}`,
  );
  for (const action of result.actions.slice(0, 80)) {
    console.log(`  - ${action.relative} — ${action.reason}`);
  }
  if (result.actions.length > 80) {
    console.log(`  … ${result.actions.length - 80} more`);
  }
  for (const skipped of result.skippedTracked) {
    console.warn(`[cleanup-retro] skipped git-tracked path: ${skipped}`);
  }
  for (const failure of result.errors) {
    console.error(`[cleanup-retro] failed: ${failure.path}: ${failure.error}`);
  }
  if (result.errors.length > 0) process.exitCode = 1;
  if (!result.apply) {
    console.log(
      "[cleanup-retro] dry-run only; rerun with --apply to delete these pre-authorized artifacts.",
    );
  }
}

const isMain =
  Boolean(process.argv[1]) &&
  path.resolve(process.argv[1]).toLowerCase() === SCRIPT_PATH.toLowerCase();
if (isMain) main();
