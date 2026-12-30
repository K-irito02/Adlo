import path from "node:path";

export const BASE_IDENTIFIER = "com.adlo.app";

/** Per-worktree dev state dir: `<adlo>/.adl-instance/`. Deliberately outside `target/`. */
export const INSTANCE_STATE_DIRNAME = ".adl-instance";

const WORKTREES_POOL = /-worktrees$/i;

function sanitizeSuffix(value) {
  return String(value)
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-+|-+$/g, "");
}

function suffixFromWorktreeDir(repoRoot) {
  const worktreeRoot = path.dirname(repoRoot);
  const poolRoot = path.dirname(worktreeRoot);
  if (!WORKTREES_POOL.test(path.basename(poolRoot))) {
    return null;
  }
  return sanitizeSuffix(path.basename(worktreeRoot)) || null;
}

/**
 * Resolve the app instance identifier for this dev run.
 *
 * A distinct identifier per worktree isolates the SQLite DB, `config.json` and
 * logs. The main worktree keeps the plain identifier; a worktree under
 * `*-worktrees/<dir>` gets `<base>.<dir>`, and `ADL_INSTANCE_ID` overrides the
 * directory-derived suffix.
 *
 * The locator lives in `<adlo>/.adl-instance/` (gitignored, survives `cargo clean`) so a
 * per-instance storage-root choice cannot leak into other instances, and routine build
 * cleanup never destroys dev databases or WebView profiles.
 */
export function resolveInstance({ repoRoot, env = process.env }) {
  const root = path.resolve(repoRoot);
  const suffix = sanitizeSuffix(env.ADL_INSTANCE_ID ?? "") || suffixFromWorktreeDir(root);
  if (!suffix) {
    return { suffix: null, identifier: BASE_IDENTIFIER, stateDir: null, locatorPath: null };
  }
  const stateDir = path.join(root, INSTANCE_STATE_DIRNAME);
  return {
    suffix,
    identifier: `${BASE_IDENTIFIER}.${suffix}`,
    stateDir,
    locatorPath: path.join(stateDir, "storage-locator.json"),
  };
}
