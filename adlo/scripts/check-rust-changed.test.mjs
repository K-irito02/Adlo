import test from "node:test";
import assert from "node:assert/strict";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { activeCheckChangedJob } from "./check-rust-changed.mjs";

test("activeCheckChangedJob detects a live check-changed log job for the worktree", () => {
  const dir = mkdtempSync(join(tmpdir(), "adl-check-rust-guard-"));
  try {
    writeFileSync(
      join(dir, "check-changed.meta.json"),
      JSON.stringify({
        name: "check-changed",
        workerPid: process.pid,
        startedAt: "2026-12-24T16:00:00.000Z",
      }),
      "utf8",
    );
    const root = join(dir, "worktree");
    const env = { ADL_LOG_ROOT: dir };
    assert.deepEqual(
      { name: activeCheckChangedJob(root, env)?.name, pid: activeCheckChangedJob(root, env)?.pid },
      { name: "check-changed", pid: process.pid },
    );
    assert.equal(activeCheckChangedJob(root, { ...env, ADL_CHECK_CHANGED_CHILD: "1" }), null);

    writeFileSync(join(dir, "check-changed.json"), JSON.stringify({ exitCode: 0 }), "utf8");
    assert.equal(activeCheckChangedJob(root, env), null);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});
