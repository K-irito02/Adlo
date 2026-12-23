/**
 * Cross-worktree disk report and build-artifact cleanup.
 *
 * Why this exists: `clean-target.ps1` only knows the current worktree, and agents
 * otherwise hand-roll recursive `Get-ChildItem` scans over 100k+ files per slot.
 *
 * Usage (from the repo root or `adlo/`):
 *   pnpm run worktree:disk                              # report all worktrees
 *   pnpm run worktree:disk -- --current                 # only this worktree
 *   pnpm run worktree:disk -- --only main,slot-1        # named worktrees only
 *   pnpm run worktree:disk -- --clean                   # delete target/
 *   pnpm run worktree:disk -- --only main --clean       # clean named worktrees
 *   pnpm run worktree:disk -- --clean --include-node-modules
 *   pnpm run worktree:disk -- --clean --dry-run
 *   pnpm run worktree:disk -- --clean --include-instance-state
 *
 * Payload default is `target/` only: `node_modules/` and `.adl-instance/` are the
 * expensive-to-rebuild dependencies/state, so deleting them is opt-in
 * (`--include-node-modules` / `--include-instance-state`).
 *
 * `--only` exists so a session can clean a worktree it does not own without
 * `cd`-ing into it (the skill forbids entering another session's worktree).
 *
 * A tree occupied by another session's non-stale `status: active` registry entry
 * is skipped unless `--force` (same guard shape as the locked dev image): the
 * parallel-branch skill only allows cleaning a tree that is not in use. Stale
 * claims (>=24h) are ignored with a NOTE; `--force` needs explicit user approval.
 *
 * Dev instance state (`<adlo>/.adl-instance/`) is preserved by default. A legacy
 * `target/adl-instance/` is migrated there before `target/` is removed. Every
 * real clean appends one line to `adlo/.adl-instance/clean-events.jsonl`, and
 * the report's `cleaned` column surfaces it, so the next session knows the tree
 * is a cold build.
 *
 * Implementation note: `describeWorktree` measures only the requested trees.
 * Reports scan `target/` plus `node_modules/` and `.adl-instance/` only with the
 * matching `--include-*` flag; existing but unmeasured directories report as
 * skipped and show `—` (a missing directory shows `0 B`). `--clean` measures only
 * the paths it is about to delete; `--dry-run` prints payload names without
 * scanning sizes.
 */
import fs from "node:fs";
import path from "node:path";
import process from "node:process";
import { spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";
import { findLockedDevExecutables } from "./dev-instance.mjs";
import { INSTANCE_STATE_DIRNAME } from "./instance-id.mjs";
import {
  blockingClaims,
  formatAge,
  listWorktrees,
  readActiveSessions,
  staleClaims,
  summarizeSessions,
} from "./worktree-registry.mjs";

const repoRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");

const BYTE_UNITS = ["B", "KB", "MB", "GB", "TB"];
const CLEAN_LOG_FILENAME = "clean-events.jsonl";

export function formatBytes(bytes) {
  let value = Number(bytes) || 0;
  let unit = 0;
  while (value >= 1024 && unit < BYTE_UNITS.length - 1) {
    value /= 1024;
    unit += 1;
  }
  const digits = unit === 0 || value >= 100 ? 0 : 1;
  return `${value.toFixed(digits)} ${BYTE_UNITS[unit]}`;
}

export function parseArgs(argv) {
  const options = {
    current: false,
    only: [],
    clean: false,
    dryRun: false,
    includeNodeModules: false,
    includeInstanceState: false,
    force: false,
    help: false,
  };
  for (let index = 0; index < argv.length; index += 1) {
    const arg = argv[index];
    if (arg === "--current") {
      options.current = true;
    } else if (arg === "--only") {
      const value = argv[index + 1];
      if (!value || value.startsWith("--")) {
        throw new Error("--only needs a value: <branch|dir>[,<...>]");
      }
      index += 1;
      // 同时接受逗号与空白分隔：`pnpm run ... -- --only a,b` 经 pnpm 转发后常变成
      // 单个含空格的参数（`"a b"`），只按逗号拆会报 unknown worktree selector。
      for (const name of value.split(/[,\s]+/)) {
        const trimmed = name.trim();
        if (trimmed && !options.only.includes(trimmed)) {
          options.only.push(trimmed);
        }
      }
    } else if (arg === "--clean") {
      options.clean = true;
    } else if (arg === "--dry-run") {
      options.dryRun = true;
    } else if (arg === "--keep-node-modules") {
      // Legacy alias: keeping dependencies is now the default.
      options.includeNodeModules = false;
    } else if (arg === "--include-node-modules") {
      options.includeNodeModules = true;
    } else if (arg === "--include-instance-state") {
      options.includeInstanceState = true;
    } else if (arg === "--force") {
      options.force = true;
    } else if (arg === "--help" || arg === "-h") {
      options.help = true;
    } else {
      throw new Error(`unknown option: ${arg}`);
    }
  }
  if (options.current && options.only.length > 0) {
    throw new Error("--current and --only are exclusive; pick one");
  }
  return options;
}

/**
 * Restrict the worktree list to the named branches / directory names / paths.
 * Empty selection = everything. An unmatched name is an error rather than a
 * silent empty run: cleaning the wrong tree set is unrecoverable.
 */
export function selectWorktrees(worktrees, selections = []) {
  if (selections.length === 0) {
    return worktrees;
  }
  const normalize = (value) =>
    path
      .resolve(value)
      .replace(/[\\/]+$/, "")
      .toLowerCase();
  const matches = (worktree, selection) =>
    (worktree.branch ?? "").toLowerCase() === selection.toLowerCase() ||
    path.basename(worktree.path).toLowerCase() === selection.toLowerCase() ||
    normalize(worktree.path) === normalize(selection);
  const picked = new Set();
  const unknown = [];
  for (const selection of selections) {
    const hits = worktrees.filter((worktree) => matches(worktree, selection));
    if (hits.length === 0) {
      unknown.push(selection);
      continue;
    }
    for (const hit of hits) {
      picked.add(hit);
    }
  }
  if (unknown.length > 0) {
    const available = worktrees.map((worktree) => worktree.branch ?? worktree.path).join(", ");
    throw new Error(`unknown worktree selector: ${unknown.join(", ")} (available: ${available})`);
  }
  return worktrees.filter((worktree) => picked.has(worktree));
}

/** Size of a directory tree in bytes/files. Symlinks are not followed. */
export function directorySize(dir) {
  let bytes = 0;
  let files = 0;
  const stack = [dir];
  while (stack.length > 0) {
    const current = stack.pop();
    let entries;
    try {
      entries = fs.readdirSync(current, { withFileTypes: true });
    } catch {
      continue;
    }
    for (const entry of entries) {
      const full = path.join(current, entry.name);
      if (entry.isDirectory()) {
        stack.push(full);
      } else if (entry.isFile()) {
        try {
          bytes += fs.statSync(full).size;
          files += 1;
        } catch {
          // File raced with cleanup; ignore.
        }
      }
    }
  }
  return { bytes, files };
}

/** Remove a tree, retrying through the Windows long-path prefix when needed. */
export function removePath(target) {
  if (!fs.existsSync(target)) {
    return false;
  }
  try {
    fs.rmSync(target, { recursive: true, force: true, maxRetries: 2 });
    return true;
  } catch (error) {
    if (process.platform !== "win32") {
      throw error;
    }
    const long = `\\\\?\\${path.resolve(target).replaceAll("/", "\\")}`;
    fs.rmSync(long, { recursive: true, force: true, maxRetries: 2 });
    return true;
  }
}

function git(args, cwd) {
  const result = spawnSync("git", ["-C", cwd, ...args], { encoding: "utf8" });
  return result.status === 0 ? (result.stdout ?? "").trim() : "";
}

function freeBytes(dir) {
  try {
    if (typeof fs.statfsSync !== "function") {
      return null;
    }
    const stats = fs.statfsSync(dir);
    return stats.bavail * stats.bsize;
  } catch {
    return null;
  }
}

export function describeWorktree(
  worktreePath,
  {
    measureTarget = true,
    measureNodeModules = false,
    measureInstanceState = false,
    measureDirty = true,
  } = {},
) {
  const adlo = path.join(worktreePath, "adlo");
  const target = path.join(adlo, "target");
  const parts = {};
  let targetBytes = 0;
  let targetFiles = 0;
  if (measureTarget && fs.existsSync(target)) {
    for (const entry of fs.readdirSync(target, { withFileTypes: true })) {
      if (!entry.isDirectory()) {
        continue;
      }
      const size = directorySize(path.join(target, entry.name));
      parts[entry.name] = size;
      targetBytes += size.bytes;
      targetFiles += size.files;
    }
  }
  const branch = git(["branch", "--show-current"], worktreePath) || "(detached)";
  const sessions = readActiveSessions(worktreePath);
  const measure = (dir, enabled) => {
    const exists = fs.existsSync(dir);
    if (exists && enabled) {
      return { ...directorySize(dir), skipped: false };
    }
    // Existing but unmeasured directories display as `—` instead of a false 0 B.
    return { bytes: 0, files: 0, skipped: exists };
  };
  return {
    path: worktreePath,
    branch,
    label: branch === "(detached)" ? path.basename(worktreePath) : branch,
    dirty: measureDirty
      ? git(["status", "--porcelain"], worktreePath).split(/\r?\n/).filter(Boolean).length
      : 0,
    target: { bytes: targetBytes, files: targetFiles, parts },
    legacyState: parts["adl-instance"] ?? { bytes: 0, files: 0 },
    state: measure(path.join(adlo, INSTANCE_STATE_DIRNAME), measureInstanceState),
    nodeModules: measure(path.join(adlo, "node_modules"), measureNodeModules),
    sessions,
  };
}

export function migrateLegacyState(adlo, target) {
  const legacy = path.join(target, "adl-instance");
  const state = path.join(adlo, INSTANCE_STATE_DIRNAME);
  if (!fs.existsSync(legacy) || fs.existsSync(state)) {
    return false;
  }
  fs.renameSync(legacy, state);
  return true;
}

export function cleanLogPath(adloPath) {
  return path.join(adloPath, INSTANCE_STATE_DIRNAME, CLEAN_LOG_FILENAME);
}

/**
 * Append one JSONL record of a completed clean. Written after deletion, so
 * `--include-instance-state` recreates a bare `.adl-instance/` holding only
 * this log — the dev DB / profile are gone either way, and the trace survives.
 */
export function recordCleanEvent(worktreePath, event) {
  const file = cleanLogPath(path.join(worktreePath, "adlo"));
  fs.mkdirSync(path.dirname(file), { recursive: true });
  fs.appendFileSync(file, `${JSON.stringify(event)}\n`, "utf8");
  return file;
}

/** Latest clean event for a worktree; null when no clean event has been recorded. */
export function readLastCleanEvent(worktreePath) {
  let text;
  try {
    text = fs.readFileSync(cleanLogPath(path.join(worktreePath, "adlo")), "utf8");
  } catch {
    return null;
  }
  const line = text.split(/\r?\n/).filter(Boolean).at(-1);
  if (!line) {
    return null;
  }
  try {
    return JSON.parse(line);
  } catch {
    return null;
  }
}

export function cleanWorktree(worktreePath, options) {
  const adlo = path.join(worktreePath, "adlo");
  const target = path.join(adlo, "target");
  const nodeModules = path.join(adlo, "node_modules");
  const state = path.join(adlo, INSTANCE_STATE_DIRNAME);

  const measuring = !options.dryRun;
  const info = describeWorktree(worktreePath, {
    measureTarget: measuring,
    measureNodeModules: measuring && options.includeNodeModules,
    measureInstanceState: measuring && options.includeInstanceState,
    measureDirty: false,
  });

  const locked = findLockedDevExecutables(adlo);
  if (locked.length > 0 && !options.force) {
    console.log(`[worktree:disk] SKIP ${info.label}: dev image locked (${locked.join(", ")})`);
    console.log("[worktree:disk]   run `pnpm --dir adlo run dev:stop` first, or pass --force");
    return { skipped: true };
  }

  const foreign = info.sessions.filter(
    ({ record }) =>
      !process.env.OPENCODE_SESSION_ID || record.owner !== process.env.OPENCODE_SESSION_ID,
  );
  const stale = staleClaims(foreign);
  if (stale.length > 0) {
    const names = stale.map(({ record, name }) => record.session ?? name).join(", ");
    console.log(
      `[worktree:disk] NOTE ${info.label}: ignoring stale claim(s) (${names}); ask the user, then --reap`,
    );
  }
  const blocking = blockingClaims(foreign);
  if (blocking.length > 0 && !options.force) {
    const claimed = blocking.map(({ record, name }) => record.session ?? name).join(", ");
    console.log(`[worktree:disk] SKIP ${info.label}: claimed by active session (${claimed})`);
    console.log("[worktree:disk]   close it, or pass --force after user approval");
    return { skipped: true };
  }

  const payload = [];
  if (fs.existsSync(target)) {
    payload.push({ name: "target", bytes: info.target.bytes });
  }
  if (options.includeNodeModules && fs.existsSync(nodeModules)) {
    payload.push({ name: "node_modules", bytes: info.nodeModules.bytes });
  }
  if (options.includeInstanceState && fs.existsSync(state)) {
    payload.push({ name: INSTANCE_STATE_DIRNAME, bytes: info.state.bytes });
  }

  if (payload.length === 0) {
    console.log(`[worktree:disk] ${info.label}: nothing to clean`);
    return { skipped: false };
  }
  if (options.dryRun) {
    console.log(
      `[worktree:disk] DRY-RUN ${info.label}: would delete ${payload
        .map((item) => item.name)
        .join(", ")}`,
    );
    return { skipped: false };
  }

  const plan = payload.map((item) => `${item.name} (${formatBytes(item.bytes)})`);
  const deleted = payload.map((item) => item.name);
  const plannedBytes = payload.reduce((sum, item) => sum + item.bytes, 0);

  const freeBefore = freeBytes(worktreePath);
  try {
    if (!options.includeInstanceState && migrateLegacyState(adlo, target)) {
      console.log(
        `[worktree:disk] ${info.label}: migrated legacy target/adl-instance -> .adl-instance`,
      );
    }
    removePath(target);
    if (options.includeNodeModules) {
      removePath(nodeModules);
    }
    if (options.includeInstanceState) {
      removePath(state);
    }
  } catch (error) {
    console.error(`[worktree:disk] FAILED ${info.label}: ${error.message}`);
    return { skipped: true };
  }

  const freeAfter = freeBytes(worktreePath);
  const freeDelta = freeBefore !== null && freeAfter !== null ? freeAfter - freeBefore : null;
  console.log(`[worktree:disk] cleaned ${info.label}: ${plan.join(", ")}`);
  if (freeDelta !== null) {
    // Planned size is the file-byte sum; the delta is what the volume actually got
    // back (allocation/rounding differ, and other processes may write meanwhile).
    console.log(
      `[worktree:disk]   reclaimed ${formatBytes(Math.max(0, freeDelta))} (planned ${formatBytes(
        plannedBytes,
      )}); free ${formatBytes(freeBefore)} -> ${formatBytes(freeAfter)}`,
    );
  }
  try {
    const file = recordCleanEvent(worktreePath, {
      at: new Date().toISOString(),
      tree: info.label,
      path: worktreePath,
      branch: info.branch,
      deleted,
      plannedBytes,
      freeBefore,
      freeAfter,
      freeDelta,
      includeNodeModules: options.includeNodeModules,
      includeInstanceState: options.includeInstanceState,
    });
    console.log(
      `[worktree:disk]   logged ${path.relative(worktreePath, file).split(path.sep).join("/")}`,
    );
  } catch (error) {
    console.error(`[worktree:disk]   clean log failed: ${error.message}`);
  }
  return { skipped: false };
}

export function usageText() {
  return [
    "Usage: pnpm run worktree:disk -- [options]",
    "",
    "  (no flags)                report every worktree",
    "  --only <branch|dir>[,…]   restrict report/clean (comma or space separated)",
    "  --current                 only the worktree containing the current directory",
    "  --clean                   delete target/ (skips a locked dev image or another",
    "                            session's non-stale active claim; stale claims are ignored)",
    "  --include-node-modules    measure node_modules in the report and delete it when cleaning",
    "  --include-instance-state  measure .adl-instance in the report and delete it when cleaning",
    "  --dry-run                 print payload names without scanning sizes or deleting",
    "  --force                   override clean skips only after explicit user approval",
    "",
    "Report: node_modules/ and .adl-instance/ are not measured unless the matching",
    "--include-* flag is passed; existing unmeasured directories show — while missing",
    "directories show 0 B. A tree is skipped when its dev image is locked or another",
    "session's non-stale active claim occupies it; stale claims (>=24h) are ignored",
    "with a NOTE. --force overrides those skips only with explicit user approval.",
    "",
    `Clean events append to <adlo>/${INSTANCE_STATE_DIRNAME}/${CLEAN_LOG_FILENAME}.`,
  ].join("\n");
}

function printUsage() {
  console.log(usageText());
}

function main() {
  let options;
  try {
    options = parseArgs(process.argv.slice(2));
  } catch (error) {
    console.error(`[worktree:disk] ${error.message}`);
    printUsage();
    process.exit(2);
  }
  if (options.help) {
    printUsage();
    return;
  }

  const toplevel = git(["rev-parse", "--show-toplevel"], repoRoot);
  if (!toplevel) {
    console.error("[worktree:disk] not inside a git worktree");
    process.exit(1);
  }

  let worktrees;
  try {
    worktrees = options.current
      ? [{ path: toplevel, branch: null, head: null, detached: false }]
      : selectWorktrees(listWorktrees(toplevel), options.only);
  } catch (error) {
    console.error(`[worktree:disk] ${error.message}`);
    process.exit(2);
  }

  if (!options.clean) {
    const free = freeBytes(toplevel);
    if (free !== null) {
      console.log(`[worktree:disk] free ${formatBytes(free)}`);
    }
    const rows = worktrees.map((worktree) => {
      const info = describeWorktree(worktree.path, {
        measureNodeModules: options.includeNodeModules,
        measureInstanceState: options.includeInstanceState,
      });
      const lastClean = readLastCleanEvent(worktree.path);
      const cleanedAt = lastClean?.at ? Date.parse(lastClean.at) : NaN;
      const optionalSize = (part) => (part.skipped ? "—" : formatBytes(part.bytes));
      return {
        branch: info.label,
        dirty: String(info.dirty),
        target: formatBytes(info.target.bytes),
        debug: formatBytes(info.target.parts.debug?.bytes ?? 0),
        release: formatBytes(info.target.parts.release?.bytes ?? 0),
        legacyState: formatBytes(info.legacyState.bytes),
        state: optionalSize(info.state),
        nodeModules: optionalSize(info.nodeModules),
        cleaned: Number.isNaN(cleanedAt) ? "—" : formatAge(Math.max(0, Date.now() - cleanedAt)),
        session: summarizeSessions(info.sessions),
        path: info.path,
      };
    });
    const columns = [
      ["branch", "branch"],
      ["dirty", "dirty"],
      ["target", "target"],
      ["debug", "debug"],
      ["release", "release"],
      ["legacy", "legacyState"],
      ["state", "state"],
      ["modules", "nodeModules"],
      ["cleaned", "cleaned"],
      ["session", "session"],
    ];
    const widths = columns.map(([header, key]) =>
      Math.max(header.length, ...rows.map((row) => String(row[key]).length)),
    );
    const render = (cells) =>
      cells.map((cell, index) => String(cell).padEnd(widths[index])).join("  ");
    console.log(`  ${render(columns.map(([header]) => header))}  path`);
    for (const row of rows) {
      console.log(`  ${render(columns.map(([, key]) => row[key]))}  ${row.path}`);
    }
    return;
  }

  const failures = worktrees.filter((worktree) => cleanWorktree(worktree.path, options).skipped);
  if (failures.length > 0) {
    process.exit(1);
  }
}

const entry = process.argv[1] ? path.resolve(process.argv[1]) : "";
if (entry === fileURLToPath(import.meta.url)) {
  main();
}
