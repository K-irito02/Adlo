import test from "node:test";
import assert from "node:assert/strict";
import { existsSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import {
  acquireRedProofLock,
  activeRedProofBlocker,
  lockRoot,
  readActiveRedProofLock,
  redProofLockPath,
} from "./worktree-lock.mjs";

test("lockRoot isolates locks per worktree", () => {
  const slot1 = lockRoot("C:/worktrees/slot-1");
  const slot2 = lockRoot("C:/worktrees/slot-2");
  assert.notEqual(slot1, slot2);
  assert.equal(redProofLockPath("C:/worktrees/slot-1").startsWith(slot1), true);
});

test("acquireRedProofLock blocks concurrent runs and release allows reacquire", () => {
  const root = mkdtempSync(join(tmpdir(), "adl-red-proof-lock-"));
  try {
    const release = acquireRedProofLock({ test: "src/a.test.ts" }, root);
    try {
      const active = readActiveRedProofLock(root);
      assert.equal(active?.pid, process.pid);
      assert.equal(active?.test, "src/a.test.ts");
      assert.match(activeRedProofBlocker(root) ?? "", /red-proof is mutating source files/);
      assert.throws(() => acquireRedProofLock({ test: "src/b.test.ts" }, root), /already running/);
    } finally {
      release();
      release();
    }
    assert.equal(existsSync(redProofLockPath(root)), false);
    const releaseAgain = acquireRedProofLock({}, root);
    releaseAgain();
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

test("stale red-proof locks with dead pids are cleaned up", () => {
  const root = mkdtempSync(join(tmpdir(), "adl-red-proof-stale-"));
  try {
    const lockPath = redProofLockPath(root);
    mkdirSync(join(lockPath, ".."), { recursive: true });
    writeFileSync(lockPath, JSON.stringify({ pid: 2147483647, test: "stale.test.ts" }));
    assert.equal(readActiveRedProofLock(root), null);
    assert.equal(existsSync(lockPath), false);
    assert.equal(activeRedProofBlocker(root), null);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});
