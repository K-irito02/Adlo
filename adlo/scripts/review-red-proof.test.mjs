import test from "node:test";
import assert from "node:assert/strict";
import { existsSync, lstatSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import {
  buildTestInvocation,
  createIsolatedCopy,
  formatLineRange,
  hasExecutedTestFailure,
  parseArgs,
  parseDiffHunks,
  parseRevertHunkSpec,
  removeIsolatedCopy,
  resolveTestTarget,
  revertHunksInText,
} from "./review-red-proof.mjs";

const SCRIPTS_DIR = path.dirname(fileURLToPath(import.meta.url));
const ADLO_DIR = path.resolve(SCRIPTS_DIR, "..");

test("parses the red-proof test, revert list and optional filters", () => {
  const options = parseArgs([
    "--test",
    "src/a.test.ts",
    "--revert",
    "adlo/frontend/src/a.ts",
    "--revert",
    "adlo/frontend/src/b.ts",
    "--revert-hunk",
    "adlo/frontend/src/c.ts:2",
    "--base",
    "HEAD~1",
    "--name",
    "covers stale echo",
    "--timeout",
    "90000",
  ]);
  assert.equal(options.test, "src/a.test.ts");
  assert.deepEqual(options.reverts, ["adlo/frontend/src/a.ts", "adlo/frontend/src/b.ts"]);
  assert.deepEqual(options.revertHunks, ["adlo/frontend/src/c.ts:2"]);
  assert.equal(options.base, "HEAD~1");
  assert.equal(options.name, "covers stale echo");
  assert.equal(options.timeoutMs, 90_000);
  assert.deepEqual(parseArgs(["--help"]), {
    help: true,
    test: null,
    reverts: [],
    revertHunks: [],
    base: "HEAD",
    name: null,
    timeoutMs: 180_000,
  });
});

test("resolves frontend and script tests with matching runner invocations", () => {
  const frontend = resolveTestTarget("adlo/frontend/vite.config.ts");
  assert.deepEqual(frontend, {
    kind: "frontend",
    file: "vite.config.ts",
    repoFile: "adlo/frontend/vite.config.ts",
  });
  const script = resolveTestTarget("adlo/scripts/dev-probe.test.mjs");
  assert.deepEqual(script, {
    kind: "node-test",
    file: "scripts/dev-probe.test.mjs",
    repoFile: "adlo/scripts/dev-probe.test.mjs",
  });
  assert.throws(() => resolveTestTarget("adlo/scripts/dev-probe.mjs"), /supports frontend tests/);
  assert.throws(
    () => resolveTestTarget("docs/agents/session-evidence.md"),
    /supports frontend tests/,
  );

  const frontendCall = buildTestInvocation(frontend, { name: "covers foo" });
  assert.equal(frontendCall.cwdKey, "tempFrontend");
  assert.ok(frontendCall.args.includes("-t"));
  assert.ok(frontendCall.args.includes("covers foo"));
  const scriptCall = buildTestInvocation(script, { name: "isPortOpen (connect)" });
  assert.equal(scriptCall.cwdKey, "tempAdlo");
  assert.deepEqual(scriptCall.args.slice(0, 2), ["--test", "--test-reporter=dot"]);
  assert.equal(scriptCall.args.at(-3), "--test-name-pattern");
  assert.equal(scriptCall.args.at(-2), "isPortOpen \\(connect\\)");
  assert.equal(scriptCall.args.at(-1), "scripts/dev-probe.test.mjs");
});

test("requires a test file and at least one revert target", () => {
  assert.throws(() => parseArgs(["--test", "src/a.test.ts"]), /at least one --revert/);
  assert.throws(() => parseArgs(["--revert", "adlo/frontend/src/a.ts"]), /--test is required/);
  assert.throws(
    () => parseArgs(["--test", "src/a.test.ts", "--revert", "x", "--timeout", "0"]),
    /--timeout/,
  );
});

test("parses hunk index and new-file line range selectors", () => {
  assert.deepEqual(parseRevertHunkSpec("adlo/frontend/src/a.ts:2"), {
    file: "adlo/frontend/src/a.ts",
    kind: "index",
    index: 2,
    raw: "adlo/frontend/src/a.ts:2",
  });
  assert.deepEqual(parseRevertHunkSpec("C:\\repo\\a.ts:10-12"), {
    file: "C:\\repo\\a.ts",
    kind: "range",
    start: 10,
    end: 12,
    raw: "C:\\repo\\a.ts:10-12",
  });
  assert.throws(() => parseRevertHunkSpec("no-selector"), /expected <file>:<hunkIndex\|start-end>/);
  assert.throws(() => parseRevertHunkSpec("a.ts:12-10"), /end < start/);
});

test("parses unified diff hunks and reverts only the selected one", () => {
  const diff = [
    "diff --git a/a.ts b/a.ts",
    "--- a/a.ts",
    "+++ b/a.ts",
    "@@ -1,2 +1,3 @@",
    " line1",
    "+added",
    " line2",
    "@@ -10,1 +11,2 @@",
    "-old",
    "+newA",
    "+newB",
  ].join("\n");
  const hunks = parseDiffHunks(diff);
  assert.equal(hunks.length, 2);
  assert.deepEqual(formatLineRange({ start: 11, end: 12 }), "11-12");
  const text = ["line1", "added", "line2", "x", "x", "x", "x", "x", "x", "x", "newA", "newB"].join(
    "\n",
  );
  const result = revertHunksInText(text, hunks, [{ hunk: hunks[1] }]);
  assert.equal(
    result.text,
    ["line1", "added", "line2", "x", "x", "x", "x", "x", "x", "x", "old"].join("\n"),
  );
  assert.deepEqual(result.applied[0].range, { start: 11, end: 12 });
});

test("reverting a pure addition deletes the added lines", () => {
  const hunks = parseDiffHunks("@@ -2,0 +3,2 @@\n+newA\n+newB");
  const result = revertHunksInText("a\nb\nnewA\nnewB\nc\n", hunks, [{ hunk: hunks[0] }]);
  assert.equal(result.text, "a\nb\nc\n");
  assert.deepEqual(result.applied[0].range, { start: 3, end: 4 });
});

test("rejects a stale hunk instead of corrupting the isolated copy", () => {
  const hunks = parseDiffHunks("@@ -1,1 +1,1 @@\n-old\n+new");
  assert.throws(
    () => revertHunksInText("different\n", hunks, [{ hunk: hunks[0] }]),
    /no longer matches the working file/,
  );
});

test("counts only executed failing tests as RED, not collection or setup errors", () => {
  assert.equal(
    hasExecutedTestFailure("frontend", 1, "Test Files  1 failed (1)\n Tests  1 failed (1)"),
    true,
  );
  assert.equal(hasExecutedTestFailure("frontend", 0, "Tests  1 passed (1)"), false);
  assert.equal(
    hasExecutedTestFailure(
      "frontend",
      1,
      'Test Files  1 failed (1)\n Tests  no tests\nError: Failed to resolve import "@testing-library/jest-dom/vitest"',
    ),
    false,
  );
  assert.equal(
    hasExecutedTestFailure("frontend", 1, "Test Files 1 failed (1)\n Tests  no tests"),
    false,
  );
  assert.equal(hasExecutedTestFailure("frontend", 1, "No test found in suite"), false);
  assert.equal(hasExecutedTestFailure("node-test", 1, "✖ sample test failed"), true);
  assert.equal(hasExecutedTestFailure("node-test", 0, "pass 1"), false);
});

test("isolated copy links adlo/node_modules so pnpm relative symlinks resolve and cleans it up", () => {
  const realAdloNodeModules = path.join(ADLO_DIR, "node_modules");
  assert.ok(existsSync(realAdloNodeModules), "adlo/node_modules must exist for this test");
  const target = resolveTestTarget("adlo/scripts/review-red-proof.test.mjs");
  const copy = createIsolatedCopy(target);
  const linked = path.join(copy.tempAdlo, "node_modules");
  try {
    assert.ok(existsSync(linked), "temp adlo/node_modules should be linked");
    assert.ok(
      lstatSync(linked).isSymbolicLink(),
      "temp adlo/node_modules should be a symlink/junction",
    );
  } finally {
    removeIsolatedCopy(copy);
  }
  assert.equal(existsSync(copy.root), false);
});
