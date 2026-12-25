import fs from "node:fs";
import path from "node:path";
import { spawnSync } from "node:child_process";

function defaultRun(projectRoot) {
  return spawnSync("codegraph status -j", {
    cwd: projectRoot,
    encoding: "utf8",
    shell: true,
    timeout: 15_000,
  });
}

/**
 * Classify `codegraph status -j` output without touching the filesystem.
 * Returns `{ state, pending, reason }` where state is `ok | stale | unknown`.
 */
export function classifyCodeGraphStatus(jsonText) {
  let data;
  try {
    data = JSON.parse(jsonText);
  } catch {
    return { state: "unknown", pending: 0, reason: "invalid-json" };
  }
  if (!data || typeof data !== "object") {
    return { state: "unknown", pending: 0, reason: "invalid-json" };
  }
  const pendingChanges = data.pendingChanges ?? {};
  const pending =
    (Number(pendingChanges.added) || 0) +
    (Number(pendingChanges.modified) || 0) +
    (Number(pendingChanges.removed) || 0);
  if (!data.initialized) {
    return { state: "stale", pending, reason: "not-initialized" };
  }
  if (data.rebuildInProgress) {
    return { state: "stale", pending, reason: "rebuild-in-progress" };
  }
  if (data.worktreeMismatch) {
    return { state: "stale", pending, reason: "worktree-mismatch" };
  }
  if (data.index?.state !== "complete") {
    return { state: "stale", pending, reason: "index-incomplete" };
  }
  if (pending > 0) {
    return { state: "stale", pending, reason: "pending-changes" };
  }
  return { state: "ok", pending: 0, reason: "up-to-date" };
}

/**
 * Read CodeGraph freshness for a project root.
 * Missing `.codegraph` is reported without spawning the CLI; when present,
 * `run` can be injected by tests to avoid invoking the real CLI.
 */
export function codegraphIndexState(projectRoot, options = {}) {
  const indexPath = path.join(projectRoot, ".codegraph");
  if (!fs.existsSync(indexPath)) {
    return { state: "missing", pending: 0, reason: "index-missing" };
  }
  const run = options.run ?? defaultRun;
  const result = run(projectRoot);
  if (!result || result.status !== 0) {
    return { state: "unknown", pending: 0, reason: "command-failed" };
  }
  return classifyCodeGraphStatus(result.stdout ?? "");
}
