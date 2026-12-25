import assert from "node:assert/strict";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import test from "node:test";

import { classifyCodeGraphStatus, codegraphIndexState } from "./codegraph-index.mjs";

const freshStatus = {
  initialized: true,
  pendingChanges: { added: 0, modified: 0, removed: 0 },
  rebuildInProgress: false,
  worktreeMismatch: null,
  index: { state: "complete" },
};

test("classifies a complete index with no pending changes as ok", () => {
  assert.deepEqual(classifyCodeGraphStatus(JSON.stringify(freshStatus)), {
    state: "ok",
    pending: 0,
    reason: "up-to-date",
  });
});

test("classifies pending changes, rebuild, mismatch and incomplete index as stale", () => {
  assert.equal(
    classifyCodeGraphStatus(
      JSON.stringify({
        ...freshStatus,
        pendingChanges: { added: 2, modified: 3, removed: 1 },
      }),
    ).state,
    "stale",
  );
  assert.equal(
    classifyCodeGraphStatus(
      JSON.stringify({
        ...freshStatus,
        rebuildInProgress: true,
      }),
    ).state,
    "stale",
  );
  assert.equal(
    classifyCodeGraphStatus(
      JSON.stringify({
        ...freshStatus,
        worktreeMismatch: { expected: "a", actual: "b" },
      }),
    ).state,
    "stale",
  );
  assert.equal(
    classifyCodeGraphStatus(
      JSON.stringify({
        ...freshStatus,
        index: { state: "building" },
      }),
    ).state,
    "stale",
  );
  assert.equal(
    classifyCodeGraphStatus(JSON.stringify({ ...freshStatus, initialized: false })).state,
    "stale",
  );
});

test("classifies malformed status output as unknown", () => {
  assert.deepEqual(classifyCodeGraphStatus("not json"), {
    state: "unknown",
    pending: 0,
    reason: "invalid-json",
  });
});

test("codegraphIndexState handles missing index and injectable runner", () => {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), "adl-codegraph-index-"));
  try {
    assert.equal(codegraphIndexState(root).state, "missing");

    fs.mkdirSync(path.join(root, ".codegraph"), { recursive: true });
    const stale = codegraphIndexState(root, {
      run: () => ({
        status: 0,
        stdout: JSON.stringify({
          ...freshStatus,
          pendingChanges: { added: 1, modified: 0, removed: 0 },
        }),
      }),
    });
    assert.equal(stale.state, "stale");
    assert.equal(stale.pending, 1);

    const failed = codegraphIndexState(root, {
      run: () => ({ status: 1, stdout: "" }),
    });
    assert.equal(failed.state, "unknown");
    assert.equal(failed.reason, "command-failed");
  } finally {
    fs.rmSync(root, { recursive: true, force: true });
  }
});
