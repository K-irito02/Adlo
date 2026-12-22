#!/usr/bin/env node
/**
 * 工作树级互斥标记：review:red-proof 临时回退源码期间登记活跃锁，
 * 其它测试 / 门禁入口看到活跃锁时拒绝启动，避免读到回退后的旧源码产生假失败。
 *
 * 锁文件按工作树目录名隔离在系统临时目录（与 run-logged 日志根同构）；
 * 进程退出后残留的锁通过 pid 存活检测自动清理。
 */
import { existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import process from "node:process";
import { fileURLToPath } from "node:url";

const DEFAULT_WORKTREE_ROOT = path.resolve(
  path.dirname(fileURLToPath(import.meta.url)),
  "..",
  "..",
);

export function lockRoot(worktreeRoot = DEFAULT_WORKTREE_ROOT) {
  const label =
    path.basename(path.resolve(worktreeRoot)).replace(/[^a-zA-Z0-9._-]/g, "-") || "worktree";
  return path.join(tmpdir(), "adl-locks", label);
}

export function redProofLockPath(worktreeRoot = DEFAULT_WORKTREE_ROOT) {
  return path.join(lockRoot(worktreeRoot), "red-proof.lock");
}

function isPidAlive(pid) {
  if (!Number.isInteger(pid) || pid <= 0) return false;
  try {
    process.kill(pid, 0);
    return true;
  } catch {
    return false;
  }
}

function readLockMeta(file) {
  try {
    return JSON.parse(readFileSync(file, "utf8"));
  } catch {
    return null;
  }
}

/** 返回当前活跃的 red-proof 锁信息；过期/损坏的锁文件会被清理。 */
export function readActiveRedProofLock(worktreeRoot = DEFAULT_WORKTREE_ROOT) {
  const file = redProofLockPath(worktreeRoot);
  if (!existsSync(file)) return null;
  const meta = readLockMeta(file);
  if (!meta || !isPidAlive(meta.pid)) {
    try {
      rmSync(file, { force: true });
    } catch {
      // 锁文件已被其它进程清理
    }
    return null;
  }
  return { ...meta, lockPath: file };
}

/** 获取 red-proof 锁；返回幂等 release 函数。已有活跃锁时抛错。 */
export function acquireRedProofLock(meta = {}, worktreeRoot = DEFAULT_WORKTREE_ROOT) {
  const active = readActiveRedProofLock(worktreeRoot);
  if (active) {
    throw new Error(
      `review:red-proof is already running (pid=${active.pid}${active.test ? `, test=${active.test}` : ""}); wait for it to finish.`,
    );
  }
  const file = redProofLockPath(worktreeRoot);
  mkdirSync(path.dirname(file), { recursive: true });
  const payload = {
    ...meta,
    pid: process.pid,
    startedAt: new Date().toISOString(),
  };
  try {
    writeFileSync(file, `${JSON.stringify(payload, null, 2)}\n`, {
      encoding: "utf8",
      flag: "wx",
    });
  } catch (error) {
    if (error && error.code === "EEXIST") {
      const raced = readActiveRedProofLock(worktreeRoot);
      if (raced) {
        throw new Error(
          `review:red-proof is already running (pid=${raced.pid}${raced.test ? `, test=${raced.test}` : ""}); wait for it to finish.`,
        );
      }
      return acquireRedProofLock(meta, worktreeRoot);
    }
    throw error;
  }
  let released = false;
  return function release() {
    if (released) return;
    released = true;
    releaseRedProofLock(file, payload.pid);
  };
}

export function releaseRedProofLock(file, pid = process.pid) {
  const meta = readLockMeta(file);
  if (!meta || meta.pid !== pid) return false;
  try {
    rmSync(file, { force: true });
    return true;
  } catch {
    return false;
  }
}

/** 活跃 red-proof 锁的阻断说明；无活跃锁时返回 null。 */
export function activeRedProofBlocker(worktreeRoot = DEFAULT_WORKTREE_ROOT) {
  const active = readActiveRedProofLock(worktreeRoot);
  if (!active) return null;
  const detail = [
    `pid=${active.pid}`,
    active.test ? `test=${active.test}` : null,
    active.startedAt ? `started=${active.startedAt}` : null,
  ]
    .filter(Boolean)
    .join(", ");
  return `review:red-proof is mutating source files in this worktree (${detail}); wait for it to finish before running tests/gates.`;
}
