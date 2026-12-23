import test from "node:test";
import assert from "node:assert/strict";
import { mkdtempSync, mkdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import {
  buildReviewState,
  fileDigest,
  parseReviewState,
  selectChangedSinceState,
  writeReviewState,
} from "./lib/review-state.mjs";

test("builds and round-trips file hashes for changed files", () => {
  const root = mkdtempSync(join(tmpdir(), "adl-review-state-"));
  try {
    mkdirSync(join(root, "src"), { recursive: true });
    writeFileSync(join(root, "src", "a.ts"), "export const a = 1;\n");
    const state = buildReviewState({
      repoRoot: root,
      base: "abc123",
      files: ["src/a.ts", "src/missing.ts"],
      recordedAt: "2026-12-24T00:00:00.000Z",
    });
    assert.equal(state.version, 1);
    assert.equal(state.base, "abc123");
    assert.match(state.files["src/a.ts"], /^[0-9a-f]{64}$/);
    assert.equal(state.files["src/missing.ts"], null);
    const statePath = join(root, "state-r1-rev1.json");
    writeReviewState(statePath, state);
    assert.deepEqual(parseReviewState(JSON.stringify(state)), state);
    assert.equal(fileDigest(join(root, "src", "a.ts")), state.files["src/a.ts"]);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

test("selects only files whose hashes changed since the previous snapshot", () => {
  const root = mkdtempSync(join(tmpdir(), "adl-review-state-"));
  try {
    mkdirSync(join(root, "src"), { recursive: true });
    writeFileSync(join(root, "src", "same.ts"), "same");
    writeFileSync(join(root, "src", "edited.ts"), "v1");
    writeFileSync(join(root, "src", "reverted.ts"), "base");
    writeFileSync(join(root, "src", "reverted.ts"), "changed");
    writeFileSync(join(root, "src", "new.ts"), "new");
    const state = buildReviewState({
      repoRoot: root,
      base: "base",
      files: ["src/same.ts", "src/edited.ts", "src/reverted.ts", "src/deleted.ts"],
    });
    writeFileSync(join(root, "src", "edited.ts"), "v2");
    writeFileSync(join(root, "src", "same.ts"), "same");
    writeFileSync(join(root, "src", "reverted.ts"), "base");
    // reverted.ts was changed at the snapshot, then restored to base; it must
    // still be checked because it differs from the snapshot state.
    const result = selectChangedSinceState({
      repoRoot: root,
      state,
      currentFiles: ["src/same.ts", "src/new.ts"],
    });
    assert.deepEqual(result.changedFiles, ["src/edited.ts", "src/new.ts", "src/reverted.ts"]);
    assert.deepEqual(result.unchangedFiles, ["src/same.ts"]);
    assert.deepEqual(result.deletedFiles, []);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

test("reports deleted files separately and rejects malformed state", () => {
  const root = mkdtempSync(join(tmpdir(), "adl-review-state-"));
  try {
    writeFileSync(join(root, "gone.ts"), "v1");
    const state = buildReviewState({ repoRoot: root, base: "base", files: ["gone.ts"] });
    rmSync(join(root, "gone.ts"));
    const result = selectChangedSinceState({ repoRoot: root, state, currentFiles: [] });
    assert.deepEqual(result.deletedFiles, ["gone.ts"]);
    assert.deepEqual(result.changedFiles, []);
    assert.throws(() => parseReviewState("not json"), /invalid review state JSON/);
    assert.throws(() => parseReviewState('{"version":1,"files":[]}'), /invalid review state/);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});
