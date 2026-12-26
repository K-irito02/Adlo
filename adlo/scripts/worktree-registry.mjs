/**
 * Shared git-worktree / session-registry helpers for cross-worktree tooling:
 * `worktree:env --all`, `worktree:disk`, `worktree:sessions`.
 *
 * The registry lives outside the repo at `<worktree-pool>/.sessions/*.json`
 * (see the parallel-branch-development skill §6).
 */
import fs from "node:fs";
import path from "node:path";
import { spawnSync } from "node:child_process";

const STALE_AFTER_MS = 24 * 60 * 60 * 1000;

/**
 * pnpm 12 在 pnpm-lock.yaml 顶部加一段 packageManagerDependencies 文档，但
 * node_modules/.pnpm/lock.yaml 只镜像原来的锁文件文档。此时仓库锁文件以该段
 * 开头，安装快照是它的尾部——按行边界比较尾部，避免把已安装的 pnpm 12 误判
 * 为 stale。pnpm 11 及更早仍走逐字节比较。
 */
function sameInstalledLock(lockBytes, installedBytes) {
  if (lockBytes.equals(installedBytes)) return true;
  if (installedBytes.length === 0) return false;
  if (lockBytes[0] !== 0x2d || lockBytes[1] !== 0x2d || lockBytes[2] !== 0x2d) {
    return false;
  }
  const offset = lockBytes.length - installedBytes.length;
  return (
    offset > 0 &&
    lockBytes[offset - 1] === 0x0a &&
    lockBytes.subarray(offset).equals(installedBytes)
  );
}

/**
 * 依赖是否落后于锁文件：pnpm 在 `node_modules/.pnpm/lock.yaml` 留一份安装时的
 * 锁快照，与仓库根 `pnpm-lock.yaml` 逐字节比较（pnpm 12 见上）。返回 `ok|stale|missing`。
 */
export function depsState(worktreePath) {
  const targets = [worktreePath, path.join(worktreePath, "adlo")];
  let missing = false;
  let stale = false;
  for (const dir of targets) {
    const lock = path.join(dir, "pnpm-lock.yaml");
    if (!fs.existsSync(lock)) {
      continue;
    }
    const installed = path.join(dir, "node_modules", ".pnpm", "lock.yaml");
    if (!fs.existsSync(installed)) {
      missing = true;
      continue;
    }
    if (!sameInstalledLock(fs.readFileSync(lock), fs.readFileSync(installed))) {
      stale = true;
    }
  }
  return missing ? "missing" : stale ? "stale" : "ok";
}

/** Run `git worktree list --porcelain` and return parsed entries. */
export function listWorktrees(cwd) {
  const result = spawnSync("git", ["-C", cwd, "worktree", "list", "--porcelain"], {
    encoding: "utf8",
  });
  if (result.status !== 0) {
    return [];
  }
  return parseWorktreePorcelain(result.stdout ?? "");
}

/** Pure parser for `git worktree list --porcelain` output. */
export function parseWorktreePorcelain(text) {
  const entries = [];
  let current = null;
  for (const line of text.split(/\r?\n/)) {
    if (line.startsWith("worktree ")) {
      if (current) {
        entries.push(current);
      }
      current = {
        path: line.slice("worktree ".length),
        branch: null,
        head: null,
        detached: false,
      };
      continue;
    }
    if (!current) {
      continue;
    }
    if (line.startsWith("branch refs/heads/")) {
      current.branch = line.slice("branch refs/heads/".length);
      continue;
    }
    if (line.startsWith("HEAD ")) {
      current.head = line.slice("HEAD ".length, "HEAD ".length + 7);
      continue;
    }
    if (line === "detached") {
      current.detached = true;
    }
  }
  if (current) {
    entries.push(current);
  }
  return entries;
}

export function sessionsDirFor(worktreePath) {
  const resolved = path.resolve(worktreePath);
  const parent = path.dirname(resolved);
  // Slot worktrees live under `<root>-worktrees/<name>`; the main worktree
  // shares the same registry at `<root>-worktrees/.sessions`.
  if (/-worktrees$/i.test(path.basename(parent))) {
    return path.join(parent, ".sessions");
  }
  const siblingPool = `${resolved}-worktrees`;
  if (fs.existsSync(siblingPool)) {
    return path.join(siblingPool, ".sessions");
  }
  // Arbitrary/test worktrees keep the historical parent `.sessions` layout.
  return path.join(parent, ".sessions");
}

/**
 * Active registry entries that claim this worktree.
 * `stale` mirrors the skill's 24h rule (file mtime, not `startedAt`); at the
 * boundary the entry counts as stale so every consumer agrees with the hint.
 */
export function readActiveSessions(worktreePath, now = Date.now()) {
  const dir = sessionsDirFor(worktreePath);
  let names;
  try {
    names = fs.readdirSync(dir);
  } catch {
    return [];
  }
  const target = path.resolve(worktreePath).toLowerCase();
  const active = [];
  for (const name of names) {
    if (!name.endsWith(".json")) {
      continue;
    }
    const file = path.join(dir, name);
    let record;
    try {
      record = JSON.parse(fs.readFileSync(file, "utf8"));
    } catch {
      continue;
    }
    if (record.status !== "active" || typeof record.worktree !== "string") {
      continue;
    }
    if (path.resolve(record.worktree).toLowerCase() !== target) {
      continue;
    }
    let ageMs = 0;
    try {
      ageMs = Math.max(0, now - fs.statSync(file).mtimeMs);
    } catch {
      ageMs = 0;
    }
    active.push({ file, name, record, ageMs, stale: ageMs >= STALE_AFTER_MS });
  }
  return active;
}

/** Non-stale active claims: the only ones that still block occupancy. */
export function blockingClaims(sessions) {
  return sessions.filter((session) => !session.stale);
}

/** Stale active claims: advisory only; registry helpers do not modify them. */
export function staleClaims(sessions) {
  return sessions.filter((session) => session.stale);
}

export function formatAge(ms) {
  const hours = Math.floor(ms / (60 * 60 * 1000));
  if (hours < 1) {
    return "just now";
  }
  if (hours < 24) {
    return `${hours}h`;
  }
  return `${Math.floor(hours / 24)}d`;
}

/** `[ENV] others` 的单项：始终显示年龄；超过 stale 阈值标记 stale。 */
export function formatForeignSession({ record, name, ageMs, stale }) {
  return `${record.session ?? name} (active, ${formatAge(ageMs)}${stale ? " stale" : ""})`;
}

/** 活跃占用达到 24h（与 stale 标记同一阈值）时给出可执行的 stale 回收命令；否则 null。 */
export function staleTakeoverHint(sessions, thresholdMs = STALE_AFTER_MS) {
  const oldestAgeMs = Math.max(...sessions.map(({ ageMs }) => ageMs));
  if (oldestAgeMs < thresholdMs) {
    return null;
  }
  // `--reap` defaults to the same 24h threshold, so no drifting --older-than suffix.
  return "pnpm --dir adlo run worktree:sessions -- --reap";
}

/** Blocked `worktree:env` 的 stderr 消息；空数组表示可以继续。 */
export function activeClaimMessages(sessions, { allowShared = false } = {}) {
  const blocking = blockingClaims(sessions);
  if (allowShared || blocking.length === 0) {
    return [];
  }
  const names = blocking.map(({ record, name }) => record?.session ?? name ?? "unknown").join(", ");
  return [
    `[worktree:env] another active session claims this worktree: ${names}; stop unless the user explicitly approved reuse.`,
    '[worktree:env] after user approval, register this session and share: pnpm --dir adlo run worktree:session -- claim <session-name> --force --note "reuse approved by user"; then rerun with: pnpm --dir adlo run worktree:env -- --allow-shared (or close the old entry after approval: pnpm --dir adlo run worktree:session -- close <old-session> --status done).',
  ];
}

/** Stale active claims no longer block entry; report them as an advisory NOTE. */
export function staleClaimNotices(sessions) {
  const stale = staleClaims(sessions);
  if (stale.length === 0) {
    return [];
  }
  const names = stale.map((session) => formatForeignSession(session)).join(", ");
  return [
    `[worktree:env] NOTE: ignoring stale active claim(s) (not blocking): ${names}`,
    `[worktree:env] ask the user before closing; then run: ${staleTakeoverHint(stale)}`,
  ];
}

/** One-line summary for the `[ENV] others` field / worktree table. */
export function summarizeSessions(sessions) {
  if (sessions.length === 0) {
    return "—";
  }
  const staleAges = sessions.filter((session) => session.stale).map((session) => session.ageMs);
  const suffix = staleAges.length > 0 ? `, ${formatAge(Math.max(...staleAges))} stale` : "";
  return `${sessions.length} active${suffix}`;
}

/**
 * 自动收口：把指定工作树（及分支）上的 `active` 会话登记改为 `done` / `merged`。
 *
 * 触发入口：post-commit（提交后）、`worktree:align`（对齐后）、`push:both`（推送后）。
 * 只改本机注册表文件；返回已收口条目供调用方打印。
 */
export function closeActiveSessions(worktreePath, options = {}) {
  const status = options.status ?? "done";
  if (!["done", "merged"].includes(status)) {
    throw new Error(`invalid session closure status: ${status} (expected done or merged)`);
  }
  const target = path.resolve(worktreePath).toLowerCase();
  const dir = sessionsDirFor(worktreePath);
  let names;
  try {
    names = fs.readdirSync(dir);
  } catch {
    return [];
  }
  const stamp = (options.now ?? new Date()).toISOString();
  const closed = [];
  for (const name of names) {
    if (!name.endsWith(".json")) {
      continue;
    }
    const file = path.join(dir, name);
    let record;
    try {
      record = JSON.parse(fs.readFileSync(file, "utf8"));
    } catch {
      continue;
    }
    if (record?.status !== "active") {
      continue;
    }
    if (
      typeof record.worktree !== "string" ||
      path.resolve(record.worktree).toLowerCase() !== target
    ) {
      continue;
    }
    if (options.branch && record.branch && record.branch !== options.branch) {
      continue;
    }
    if (options.skipKeepActive && record.keepActive === true) {
      continue;
    }
    record.status = status;
    record.endedAt = stamp;
    if (options.note) {
      record.closure = options.note;
    }
    if (status === "merged") {
      record.mergedAt = stamp;
      record.mergedInto = options.mergedInto ?? "main";
      if (options.mergeCommit) {
        record.mergeCommit = options.mergeCommit;
      }
    }
    fs.writeFileSync(file, `${JSON.stringify(record, null, 2)}\n`, "utf8");
    closed.push({ name, file, record });
  }
  return closed;
}

/** 最近一条自动收口（`closure` 以 `auto-closed` 开头）的登记，供 pre-commit 提示重新 claim。 */
export function findRecentAutoClosedSession(worktreePath, { branch = null } = {}) {
  const target = path.resolve(worktreePath).toLowerCase();
  const dir = sessionsDirFor(worktreePath);
  let names;
  try {
    names = fs.readdirSync(dir);
  } catch {
    return null;
  }
  let best = null;
  for (const name of names) {
    if (!name.endsWith(".json")) {
      continue;
    }
    const file = path.join(dir, name);
    let record;
    try {
      record = JSON.parse(fs.readFileSync(file, "utf8"));
    } catch {
      continue;
    }
    if (
      typeof record?.closure !== "string" ||
      !record.closure.startsWith("auto-closed") ||
      typeof record.worktree !== "string" ||
      path.resolve(record.worktree).toLowerCase() !== target ||
      (branch && record.branch && record.branch !== branch)
    ) {
      continue;
    }
    const at = Date.parse(record.endedAt ?? "") || 0;
    if (!best || at > best.at) {
      best = { name, file, record, at };
    }
  }
  return best;
}

export { STALE_AFTER_MS };
