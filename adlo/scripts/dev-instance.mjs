/**
 * Dev-instance helpers shared by worktree tooling (importers name themselves at
 * their call sites).
 *
 * The Rune desktop app (`adlo-rune`) and its `adl-server` child live under
 * `<adlo>/target/debug/`. A running instance keeps both images open, which makes
 * rebuilding/staging trigger `PermissionDenied` on Windows. Detection is
 * path-scoped so another worktree's instance (or an installed release build) is
 * left untouched.
 */
import fs from "node:fs";
import path from "node:path";

export function devExecutables(repoRoot) {
  const base = path.join(path.resolve(repoRoot), "target", "debug");
  const suffix = process.platform === "win32" ? ".exe" : "";
  return {
    app: path.join(base, `adlo-rune${suffix}`),
    server: path.join(base, `adl-server${suffix}`),
  };
}

/** True when the file exists and cannot be opened for writing (typically a running image). */
export function isExeLocked(file) {
  try {
    const fd = fs.openSync(file, "r+");
    fs.closeSync(fd);
    return false;
  } catch (error) {
    return !(error && error.code === "ENOENT");
  }
}

/** Paths among this worktree's dev images that are currently locked by a running process. */
export function findLockedDevExecutables(repoRoot) {
  const { app, server } = devExecutables(repoRoot);
  return [app, server].filter((file) => isExeLocked(file));
}
