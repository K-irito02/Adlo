import test from "node:test";
import assert from "node:assert/strict";
import { existsSync, lstatSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import path, { join } from "node:path";
import { fileURLToPath } from "node:url";
import {
  buildBatchPlanFromAck,
  buildTestInvocation,
  createIsolatedCopy,
  formatLineRange,
  formatRevertSummary,
  hasExecutedTestFailure,
  isTestLikePath,
  parseAckBatchCases,
  parseAckManualCases,
  parseArgs,
  parseDiffHunks,
  parseRevertHunkSpec,
  recordAckEvidence,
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
    "adlo/rune-app/src/a.ts",
    "--revert",
    "adlo/rune-app/src/b.ts",
    "--revert-hunk",
    "adlo/rune-app/src/c.ts:2",
    "--base",
    "HEAD~1",
    "--name",
    "covers stale echo",
    "--timeout",
    "90000",
  ]);
  assert.equal(options.test, "src/a.test.ts");
  assert.deepEqual(options.reverts, ["adlo/rune-app/src/a.ts", "adlo/rune-app/src/b.ts"]);
  assert.deepEqual(options.revertHunks, ["adlo/rune-app/src/c.ts:2"]);
  assert.equal(options.base, "HEAD~1");
  assert.equal(options.baseExplicit, true);
  assert.equal(options.fromTestsAck, null);
  assert.equal(options.name, "covers stale echo");
  assert.equal(options.timeoutMs, 90_000);
  assert.deepEqual(parseArgs(["--help"]), {
    help: true,
    test: null,
    reverts: [],
    revertHunks: [],
    base: "HEAD",
    baseExplicit: false,
    fromTestsAck: null,
    name: null,
    timeoutMs: 180_000,
    recordAck: false,
    conciseAck: false,
  });
  const batch = parseArgs(["--from-tests-ack", ".review-diffs/tests-ack-r1-rev2.md"]);
  assert.equal(batch.fromTestsAck, ".review-diffs/tests-ack-r1-rev2.md");
  assert.equal(batch.baseExplicit, false);
  const recording = parseArgs([
    "--from-tests-ack",
    ".review-diffs/tests-ack-r1-rev2.md",
    "--record-ack",
    "--concise-ack",
  ]);
  assert.equal(recording.recordAck, true);
  assert.equal(recording.conciseAck, true);
  assert.throws(() => parseArgs(["--record-ack"]), /--record-ack requires --from-tests-ack/);
  assert.throws(
    () => parseArgs(["--from-tests-ack", ".review-diffs/tests-ack-r1-rev2.md", "--concise-ack"]),
    /--concise-ack requires --record-ack/,
  );
});

test("formats concise revert summaries with path cap for ack evidence", () => {
  const plan = [
    {
      file: "adlo/rune-app/src/a.tsx",
      labels: ["adlo/rune-app/src/a.tsx (whole file, lines 1-20, 30-44)"],
    },
    { file: "adlo/rune-app/src/b.tsx", labels: ["adlo/rune-app/src/b.tsx:10-12 [hunk #1]"] },
    { file: "adlo/rune-app/src/c.tsx", labels: ["adlo/rune-app/src/c.tsx:3 [hunk #2]"] },
    { file: "adlo/rune-app/src/d.tsx", labels: ["adlo/rune-app/src/d.tsx:7 [hunk #3]"] },
  ];
  assert.match(formatRevertSummary(plan), /whole file, lines 1-20/);
  assert.equal(
    formatRevertSummary(plan, { concise: true }),
    "adlo/rune-app/src/a.tsx; adlo/rune-app/src/b.tsx; adlo/rune-app/src/c.tsx 等 4 个文件",
  );
  assert.equal(
    formatRevertSummary(plan.slice(0, 2), { concise: true }),
    "adlo/rune-app/src/a.tsx; adlo/rune-app/src/b.tsx",
  );
  assert.equal(formatRevertSummary([], { concise: true }), "");
});

test("records isolated red-proof evidence into unchecked ack lines only", () => {
  const ack = [
    "# New tests ack — rev2",
    "- [ ] adlo/rune-app/src/a.test.ts::first case — 待填：删掉哪行会变红",
    "- [x] adlo/rune-app/src/a.test.ts::second case — 人工证据保留",
    "- [ ] adlo/rune-app/src/b.test.ts::third case — 待填",
  ].join("\n");
  const recorded = recordAckEvidence(ack, [
    {
      key: "adlo/rune-app/src/a.test.ts::first case",
      passed: true,
      evidence: "实测隔离回退 adlo/rune-app/src/a.tsx:1-2 后失败（exit=1）",
    },
    {
      key: "adlo/rune-app/src/a.test.ts::second case",
      passed: true,
      evidence: "新证据不应覆盖人工勾选",
    },
    {
      key: "adlo/rune-app/src/b.test.ts::third case",
      passed: false,
      evidence: "未变红不回填",
    },
  ]);
  assert.equal(recorded.written, 1);
  assert.match(
    recorded.text,
    /- \[x\] adlo\/rune-app\/src\/a\.test\.ts::first case — 实测隔离回退 adlo\/rune-app\/src\/a\.tsx:1-2 后失败（exit=1）/,
  );
  assert.match(
    recorded.text,
    /- \[x\] adlo\/rune-app\/src\/a\.test\.ts::second case — 人工证据保留/,
  );
  assert.match(recorded.text, /- \[ \] adlo\/rune-app\/src\/b\.test\.ts::third case — 待填/);
});

test("resolves script and Rust tests with matching runner invocations", () => {
  const script = resolveTestTarget("adlo/scripts/worktree-disk.test.mjs");
  assert.deepEqual(script, {
    kind: "node-test",
    file: "scripts/worktree-disk.test.mjs",
    repoFile: "adlo/scripts/worktree-disk.test.mjs",
  });
  const rustLib = resolveTestTarget("adlo/crates/pty/src/session_manager.rs");
  assert.deepEqual(rustLib, {
    kind: "rust",
    file: "adlo/crates/pty/src/session_manager.rs",
    repoFile: "adlo/crates/pty/src/session_manager.rs",
    packageName: "adl-pty",
    targetArgs: ["--lib"],
  });
  const rustIntegration = resolveTestTarget("adlo/crates/pty/tests/conpty_passthrough.rs");
  assert.deepEqual(rustIntegration, {
    kind: "rust",
    file: "adlo/crates/pty/tests/conpty_passthrough.rs",
    repoFile: "adlo/crates/pty/tests/conpty_passthrough.rs",
    packageName: "adl-pty",
    targetArgs: ["--test", "conpty_passthrough"],
  });
  assert.throws(
    () => resolveTestTarget("adlo/scripts/worktree-disk.mjs"),
    /supports node test files/,
  );
  assert.throws(
    () => resolveTestTarget("adlo/scripts/check-script-lint.mjs"),
    /supports node test files/,
  );

  const rustCall = buildTestInvocation(rustLib, { name: "waits_for_read" });
  assert.equal(rustCall.cwdKey, "tempAdlo");
  assert.deepEqual(rustCall.args.slice(0, 4), ["test", "--color", "never", "--offline"]);
  assert.ok(rustCall.args.includes("-p"));
  assert.ok(rustCall.args.includes("adl-pty"));
  assert.ok(rustCall.args.includes("--lib"));
  assert.equal(rustCall.args.at(-1), "waits_for_read");
  const integrationCall = buildTestInvocation(rustIntegration, { name: "keeps_lock" });
  assert.ok(integrationCall.args.includes("--test"));
  assert.ok(integrationCall.args.includes("conpty_passthrough"));
  assert.equal(integrationCall.args.at(-1), "keeps_lock");

  const scriptCall = buildTestInvocation(script, { name: "formatBytes picks a readable unit" });
  assert.equal(scriptCall.cwdKey, "tempAdlo");
  assert.deepEqual(scriptCall.args.slice(0, 2), ["--test", "--test-reporter=dot"]);
  assert.equal(scriptCall.args.at(-3), "--test-name-pattern");
  assert.equal(scriptCall.args.at(-2), "formatBytes picks a readable unit");
  assert.equal(scriptCall.args.at(-1), "scripts/worktree-disk.test.mjs");

  const packageTest = resolveTestTarget("adlo/packages/plugin-sdk/test/capability-parity.test.mjs");
  assert.equal(packageTest.kind, "node-test");
  assert.equal(packageTest.file, "packages/plugin-sdk/test/capability-parity.test.mjs");
  const runeRust = resolveTestTarget("adlo/rune-app/src/lib.rs");
  assert.deepEqual(runeRust, {
    kind: "rust",
    file: "adlo/rune-app/src/lib.rs",
    repoFile: "adlo/rune-app/src/lib.rs",
    packageName: "adlo-rune",
    targetArgs: ["--lib"],
  });
  const engineRust = resolveTestTarget("adlo/browser-engine/src/extensions.rs");
  assert.equal(engineRust.packageName, "adlo-browser-engine");
  assert.deepEqual(engineRust.targetArgs, ["--bins"]);
  assert.equal(
    hasExecutedTestFailure("node-test", 1, "Could not find 'packages/missing.test.mjs'"),
    false,
  );
});

test("isolated copy includes package node tests and referenced workspace trees", () => {
  const tempRoot = mkdtempSync(join(tmpdir(), "adl-red-proof-packages-"));
  const target = resolveTestTarget("adlo/packages/plugin-sdk/test/capability-parity.test.mjs");
  const copy = createIsolatedCopy(target, { tempRoot });
  try {
    for (const rel of [
      "adlo/packages/plugin-sdk/test/capability-parity.test.mjs",
      "adlo/crates/pty/Cargo.toml",
      "adlo/rune-app/Cargo.toml",
      "adlo/browser-engine/Cargo.toml",
    ]) {
      assert.equal(existsSync(join(copy.root, rel)), true, rel);
    }
  } finally {
    removeIsolatedCopy(copy);
  }
  const scriptTemp = mkdtempSync(join(tmpdir(), "adl-red-proof-script-"));
  const scriptTarget = resolveTestTarget("adlo/scripts/check-rust-changed.test.mjs");
  const scriptCopy = createIsolatedCopy(scriptTarget, { tempRoot: scriptTemp });
  try {
    for (const rel of [
      "adlo/crates/pty/Cargo.toml",
      "adlo/rune-app/Cargo.toml",
      "adlo/browser-engine/Cargo.toml",
    ]) {
      assert.equal(existsSync(join(scriptCopy.root, rel)), true, rel);
    }
  } finally {
    removeIsolatedCopy(scriptCopy);
  }
});

test("requires a test file and at least one revert target", () => {
  assert.throws(() => parseArgs(["--test", "src/a.test.ts"]), /at least one --revert/);
  assert.throws(() => parseArgs(["--revert", "adlo/rune-app/src/a.ts"]), /--test is required/);
  assert.throws(
    () => parseArgs(["--test", "src/a.test.ts", "--revert", "x", "--timeout", "0"]),
    /--timeout/,
  );
  assert.throws(
    () => parseArgs(["--test", "src/a.test.ts", "--from-tests-ack", "tests.md"]),
    /not both/,
  );
});

test("parses and dedupes tests-ack cases while skipping title-only renames", () => {
  const ack = [
    "- [x] adlo/rune-app/src/a.test.ts::first case — 删掉 a.ts:1 会红",
    "- [ ] adlo/rune-app/src/b.test.ts::second (case) — 待填：删掉哪行会变红",
    "- [x] adlo/rune-app/src/c.test.ts::old title — 既有用例仅改名（断言与正文未变），无需删除性推演",
    "- [x] adlo/rune-app/src/a.test.ts::first case — duplicate ignored",
  ].join("\n");
  assert.deepEqual(parseAckBatchCases(ack), [
    { test: "adlo/rune-app/src/a.test.ts", name: "first case" },
    { test: "adlo/rune-app/src/b.test.ts", name: "second (case)" },
  ]);
  assert.equal(isTestLikePath("adlo/rune-app/src/a.test.tsx"), true);
  assert.equal(isTestLikePath("adlo/rune-app/src/__tests__/helpers.ts"), true);
  assert.equal(isTestLikePath("adlo/rune-app/src/a.ts"), false);
  assert.equal(isTestLikePath("adlo/crates/pty/tests/conpty_passthrough.rs"), true);
  assert.equal(isTestLikePath("adlo/crates/pty/src/session_manager.rs"), false);
});

test("skips manual-red-proof ack lines in batch mode while keeping them ackable", () => {
  const ack = [
    "- [x] adlo/scripts/check-a.test.mjs::manual case — manual-red-proof：修复前工作树实跑变红（Tests 1 failed）",
    "- [ ] adlo/scripts/check-b.test.mjs::auto case — 待填",
  ].join("\n");
  assert.deepEqual(parseAckBatchCases(ack), [
    { test: "adlo/scripts/check-b.test.mjs", name: "auto case" },
  ]);
  assert.deepEqual(parseAckManualCases(ack), [
    {
      test: "adlo/scripts/check-a.test.mjs",
      name: "manual case",
      evidence: "manual-red-proof：修复前工作树实跑变红（Tests 1 failed）",
    },
  ]);

  const dir = mkdtempSync(join(tmpdir(), "adl-red-proof-manual-"));
  try {
    const ackPath = join(dir, "tests-ack-r1-rev1.md");
    writeFileSync(ackPath, ack, "utf8");
    writeFileSync(
      join(dir, "manifest-r1-rev1.md"),
      "## Scope ownership\n\n### a (4)\n- adlo/scripts/check-a.mjs\n- adlo/scripts/check-a.test.mjs\n- adlo/scripts/check-b.mjs\n- adlo/scripts/check-b.test.mjs\n",
      "utf8",
    );
    const plan = buildBatchPlanFromAck({ ackPath });
    assert.equal(plan.cases.length, 1);
    assert.equal(plan.manualSkipped.length, 1);
    assert.equal(plan.manualSkipped[0].name, "manual case");
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("builds a batch plan from tests-ack, manifest scope and state base", () => {
  const dir = mkdtempSync(join(tmpdir(), "adl-red-proof-batch-"));
  try {
    const ackPath = join(dir, "tests-ack-r1-rev2.md");
    writeFileSync(
      ackPath,
      [
        "- [ ] adlo/scripts/check-b.test.mjs::case one — 待填",
        "- [x] adlo/scripts/check-a.test.mjs::case two — 删掉 check-a.mjs:3 会红",
      ].join("\n"),
      "utf8",
    );
    writeFileSync(
      join(dir, "state-r1-rev2.json"),
      JSON.stringify({ version: 1, base: "abc123def456", files: {} }),
      "utf8",
    );
    writeFileSync(
      join(dir, "manifest-r1-rev2.md"),
      [
        "# Review manifest — r1 rev2",
        "",
        "## Scope ownership",
        "",
        "### feature-a (2)",
        "- adlo/scripts/check-b.mjs",
        "- adlo/scripts/check-b.test.mjs",
        "",
        "### tooling (3)",
        "- adlo/scripts/check-a.mjs",
        "- adlo/scripts/check-a.test.mjs",
        "- adlo/crates/demo/src/lib.rs",
        "",
      ].join("\n"),
      "utf8",
    );

    const plan = buildBatchPlanFromAck({ ackPath });
    assert.equal(plan.base, "abc123def456");
    assert.equal(plan.phase, "r1");
    assert.equal(plan.rev, 2);
    assert.deepEqual(
      plan.cases.map((entry) => ({
        test: entry.test,
        name: entry.name,
        reverts: entry.reverts,
        revertHunks: entry.revertHunks,
      })),
      [
        {
          test: "adlo/scripts/check-b.test.mjs",
          name: "case one",
          reverts: ["adlo/scripts/check-b.mjs"],
          revertHunks: [],
        },
        {
          test: "adlo/scripts/check-a.test.mjs",
          name: "case two",
          reverts: ["adlo/scripts/check-a.mjs"],
          revertHunks: [],
        },
      ],
    );

    const explicit = buildBatchPlanFromAck({
      ackPath,
      explicitBase: "HEAD~1",
      reverts: ["adlo/scripts/check-b.mjs"],
      revertHunks: ["adlo/scripts/check-a.mjs:2-3"],
    });
    assert.equal(explicit.base, "HEAD~1");
    for (const entry of explicit.cases) {
      assert.deepEqual(entry.reverts, ["adlo/scripts/check-b.mjs"]);
      assert.deepEqual(entry.revertHunks, ["adlo/scripts/check-a.mjs:2-3"]);
    }
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("batch plan maps Rust integration tests to prod files and rejects inline Rust tests without hunk", () => {
  const dir = mkdtempSync(join(tmpdir(), "adl-red-proof-rust-batch-"));
  try {
    const ackPath = join(dir, "tests-ack-r1-rev1.md");
    writeFileSync(ackPath, "- [ ] adlo/crates/demo/tests/it.rs::integration_case — 待填\n", "utf8");
    writeFileSync(
      join(dir, "manifest-r1-rev1.md"),
      [
        "## Scope ownership",
        "",
        "### rust-demo (3)",
        "- adlo/crates/demo/src/lib.rs",
        "- adlo/crates/demo/tests/it.rs",
        "- adlo/crates/demo/tests/common.rs",
      ].join("\n"),
      "utf8",
    );
    const plan = buildBatchPlanFromAck({ ackPath });
    assert.deepEqual(plan.cases[0].reverts, ["adlo/crates/demo/src/lib.rs"]);
    writeFileSync(
      ackPath,
      [
        "- [ ] adlo/crates/demo/tests/it.rs::integration_case — 待填",
        "- [ ] adlo/crates/demo/src/lib.rs::inline_case — 待填",
      ].join("\n"),
      "utf8",
    );
    assert.throws(
      () => buildBatchPlanFromAck({ ackPath }),
      /Rust inline test adlo\/crates\/demo\/src\/lib\.rs shares its file/,
    );
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("batch plan fails early when manifest ownership cannot resolve a test", () => {
  const dir = mkdtempSync(join(tmpdir(), "adl-red-proof-batch-missing-"));
  try {
    const ackPath = join(dir, "tests-ack-r1-rev1.md");
    writeFileSync(ackPath, "- [ ] adlo/rune-app/src/unowned.test.ts::lost — 待填\n", "utf8");
    writeFileSync(
      join(dir, "manifest-r1-rev1.md"),
      ["## Scope ownership", "", "### other (1)", "- adlo/rune-app/src/other.ts"].join("\n"),
      "utf8",
    );
    assert.throws(() => buildBatchPlanFromAck({ ackPath }), /cannot find .*scope ownership/);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("parses hunk index and new-file line range selectors", () => {
  assert.deepEqual(parseRevertHunkSpec("adlo/rune-app/src/a.ts:2"), {
    file: "adlo/rune-app/src/a.ts",
    kind: "index",
    index: 2,
    raw: "adlo/rune-app/src/a.ts:2",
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
    hasExecutedTestFailure(
      "node-test",
      1,
      'not ok 1 - sample\nError: Failed to resolve import "missing"',
    ),
    false,
  );
  assert.equal(hasExecutedTestFailure("node-test", 1, "Failed to load url sample"), false);
  assert.equal(hasExecutedTestFailure("node-test", 1, "✖ sample test failed"), true);
  assert.equal(hasExecutedTestFailure("node-test", 0, "pass 1"), false);
  assert.equal(
    hasExecutedTestFailure(
      "rust",
      101,
      "test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out",
    ),
    true,
  );
  assert.equal(
    hasExecutedTestFailure("rust", 101, "error[E0425]: cannot find function `helper`"),
    false,
  );
  assert.equal(hasExecutedTestFailure("rust", 0, "test result: ok. 1 passed; 0 failed"), false);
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
