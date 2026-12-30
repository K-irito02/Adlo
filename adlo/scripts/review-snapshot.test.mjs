import test from "node:test";
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import {
  buildDefaultScopeOwnership,
  buildScopeOwnership,
  collectCheckedTestAckKeys,
  collectClaimHints,
  collectNewTests,
  extractRustTestNames,
  extractRustTestNamesFromDiff,
  extractTestTitles,
  findSuspiciousUntracked,
  isGeneratedArtifact,
  isTitleOnlyRename,
  latestReportNeedsConfirmation,
  matchesScopePattern,
  parseArgs,
  parseScopesInput,
  parseTestsAckLine,
  phaseHandoffReminder,
  readManifestScopeFiles,
  resolveAutoScopesFile,
  safeSnapshotName,
  scopesInputTargetsSnapshotScopesFile,
  suggestScopeGlobs,
  suggestScopeSnippet,
  describeSnapshotBasePolicy,
  selectSnapshotBase,
  usesSnapshotMergeBase,
  validateClaimAck,
  validateTestsAck,
  writeClaimAckTemplate,
  writeTestsAckTemplate,
} from "./review-snapshot.mjs";

test("selectSnapshotBase uses HEAD for uncommitted worktrees and describes the policy", () => {
  assert.deepEqual(selectSnapshotBase({ explicit: null, uncommittedChanges: true }), {
    base: "HEAD",
    mode: "uncommitted",
  });
  assert.deepEqual(selectSnapshotBase({ explicit: "HEAD", uncommittedChanges: true }), {
    base: "HEAD",
    mode: "explicit",
  });
  assert.equal(selectSnapshotBase({ explicit: null, uncommittedChanges: false }), null);
  assert.equal(usesSnapshotMergeBase("merge-base"), true);
  assert.equal(usesSnapshotMergeBase("auto"), true);
  assert.equal(usesSnapshotMergeBase("HEAD"), false);
  assert.equal(usesSnapshotMergeBase(null), false);
  const policy = describeSnapshotBasePolicy({ base: "HEAD", mode: "uncommitted" });
  assert.match(policy, /未提交/);
  assert.match(policy, /HEAD/);
  assert.match(policy, /--base merge-base/);
});

test("phaseHandoffReminder fires from rev2 and on entering R2", () => {
  assert.equal(phaseHandoffReminder("r1", 1), null);
  assert.match(phaseHandoffReminder("r1", 2), /handoff 提醒/);
  assert.match(phaseHandoffReminder("r1", 2), /review:handoff/);
  assert.match(phaseHandoffReminder("r2", 1), /handoff 提醒/);
});

test("latestReportNeedsConfirmation flags unchanged scopes whose latest report has findings", () => {
  const dir = mkdtempSync(join(tmpdir(), "adl-confirm-"));
  try {
    writeFileSync(join(dir, "legacy-removal-r1-rev2-report.md"), "- 需修复项：2\n");
    writeFileSync(join(dir, "legacy-removal-r1-rev3-report.md"), "- 需修复项：0\n");
    assert.equal(latestReportNeedsConfirmation(dir, "r1", "legacy-removal"), false);
    writeFileSync(join(dir, "legacy-removal-r2-rev1-report.md"), "- 需修复项：1\n");
    assert.equal(latestReportNeedsConfirmation(dir, "r2", "legacy-removal"), true);
    assert.equal(latestReportNeedsConfirmation(dir, "r2", "missing-scope"), false);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("readManifestScopeFiles extracts per-scope file lists", () => {
  const manifest = [
    "## Scope ownership",
    "",
    "### alpha (2)",
    "- adlo/a.ts",
    "- adlo/b.ts",
    "",
    "### 未归属 (1)",
    "- adlo/x.ts",
    "",
    "## 文件分组",
    "",
    "### other",
  ].join("\n");
  const scopes = readManifestScopeFiles(manifest);
  assert.deepEqual([...scopes.keys()], ["alpha"]);
  assert.deepEqual(scopes.get("alpha"), ["adlo/a.ts", "adlo/b.ts"]);
});

test("rejects numeric and temp-looking untracked files", () => {
  assert.deepEqual(
    findSuspiciousUntracked([
      "adlo/rune-app/11",
      "adlo/rune-app/12",
      "adlo\\rune-app\\13",
      "notes.log",
      "script.tmp",
      "debug.out",
    ]),
    [
      "adlo/rune-app/11",
      "adlo/rune-app/12",
      "adlo\\rune-app\\13",
      "notes.log",
      "script.tmp",
      "debug.out",
    ],
  );
});

test("keeps normal new source and docs files", () => {
  assert.deepEqual(
    findSuspiciousUntracked([
      "adlo/rune-app/src/feature/new.ts",
      "docs/adr/0014-example.md",
      ".review-diffs/tmp/check.txt",
    ]),
    [],
  );
});

test("extracts inline and folded test titles from added lines", () => {
  const titles = extractTestTitles([
    "  it('inline title', async () => {",
    "  it(",
    "    'folded title',",
    '  test.each([1])("each title", () => {',
    "  const it = 1;",
  ]);
  assert.deepEqual(titles, ["inline title", "folded title", "each title"]);
});

test("extracts parameterized it.each/test.each titles across multi-line tables", () => {
  const titles = extractTestTitles([
    "  it.each([",
    "    ['black', 0],",
    "    ['light gray', 240],",
    "  ])('WebGL2 treats equal-channel %s emoji pixels as color tiles', (_name, channel) => {",
    "  test.each([['a', 1]])('single-line table %s', () => {",
    "  it.each([1])(",
    "    'folded each title',",
    "    () => {",
    "  });",
  ]);
  assert.deepEqual(titles, [
    "WebGL2 treats equal-channel %s emoji pixels as color tiles",
    "single-line table %s",
    "folded each title",
  ]);
});

test("collectNewTests includes parameterized cases from multi-line tables", () => {
  const dir = mkdtempSync(join(tmpdir(), "adl-review-param-tests-"));
  try {
    const file = "param.test.ts";
    writeFileSync(
      join(dir, `${safeSnapshotName(file)}-r1-rev1.diff`),
      [
        "+++ b/param.test.ts",
        "+  it.each([",
        "+    ['black', 0],",
        "+  ])('keeps %s tile', () => {",
        "+  });",
      ].join("\n"),
    );
    const result = collectNewTests([file], dir, "r1", 1);
    assert.deepEqual(result.cases, [{ file, name: "keeps %s tile" }]);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("extracts Rust #[test]/#[tokio::test] function names and collects them in new tests", () => {
  assert.deepEqual(
    extractRustTestNames([
      "    #[tokio::test(start_paused = true)]",
      "    async fn waits_for_read() {",
      "    #[test]",
      "    fn plain_case() {",
    ]),
    ["waits_for_read", "plain_case"],
  );
  assert.deepEqual(
    extractRustTestNamesFromDiff(
      [
        "@@ -10,3 +10,5 @@",
        "     #[tokio::test]",
        "-    async fn old_case() {",
        "+    async fn renamed_case() {",
        "+    #[test]",
        "+    fn added_case() {",
      ].join("\n"),
    ),
    ["renamed_case", "added_case"],
  );
  const dir = mkdtempSync(join(tmpdir(), "adl-review-rust-tests-"));
  try {
    const file = "adlo/crates/demo/src/lib.rs";
    writeFileSync(
      join(dir, `${safeSnapshotName(file)}-r1-rev1.diff`),
      [
        "+++ b/adlo/crates/demo/src/lib.rs",
        "+    #[test]",
        "+    fn inline_case() {",
        "+    #[tokio::test]",
        "+    #[ignore]",
        "+    async fn ignored_case() {",
      ].join("\n"),
    );
    const result = collectNewTests([file], dir, "r1", 1);
    assert.deepEqual(result.cases, [
      { file, name: "inline_case" },
      { file, name: "ignored_case" },
    ]);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("collectNewTests keeps only test files and dedupes by file+title", () => {
  const dir = mkdtempSync(join(tmpdir(), "adl-review-tests-"));
  try {
    writeFileSync(
      join(dir, "a_test.test.ts-r1-rev1.diff"),
      ["+++ b/x", "+  it('dup', () => {});", "+  it('dup', () => {});"].join("\n"),
    );
    writeFileSync(
      join(dir, "a_src.ts-r1-rev1.diff"),
      ["+++ b/x", "+  it('not a test file', () => {});"].join("\n"),
    );
    const result = collectNewTests(["a_test.test.ts", "a_src.ts"], dir, "r1", 1);
    assert.deepEqual(result.cases, [{ file: "a_test.test.ts", name: "dup" }]);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("detects title-only test renames as auto-acked existing cases", () => {
  const diff = [
    "@@ -10,2 +10,2 @@",
    "-  it('old title', () => {",
    "+  it('new title', () => {",
    "@@ -30,2 +30,2 @@",
    "-  it('changed title', () => {",
    "-    expect(value).toBe(1);",
    "+  it('changed title plus assertion', () => {",
    "+    expect(value).toBe(2);",
  ].join("\n");
  assert.equal(isTitleOnlyRename(diff, "new title"), true);
  assert.equal(isTitleOnlyRename(diff, "changed title plus assertion"), false);

  const dir = mkdtempSync(join(tmpdir(), "adl-review-rename-"));
  try {
    writeFileSync(join(dir, "a_test.test.ts-r1-rev1.diff"), diff);
    const result = collectNewTests(["a_test.test.ts"], dir, "r1", 1);
    assert.deepEqual(result.cases, [
      { file: "a_test.test.ts", name: "new title", renameOnly: true },
      { file: "a_test.test.ts", name: "changed title plus assertion" },
    ]);
    const ackPath = join(dir, "tests-ack-r1-rev1.md");
    writeTestsAckTemplate(ackPath, "r1", 1, result.cases);
    const ackText = readFileSync(ackPath, "utf8");
    assert.match(ackText, /\[x\] a_test\.test\.ts::new title — 既有用例仅改名/);
    assert.match(ackText, /\[ \] a_test\.test\.ts::changed title plus assertion/);
    assert.deepEqual(validateTestsAck("", result.cases).missing, [result.cases[1]]);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("renaming a test already acked in an earlier rev inherits its ack", () => {
  const dir = mkdtempSync(join(tmpdir(), "adl-review-rename-prior-"));
  try {
    const file = "adlo/scripts/check-gate-composition.test.mjs";
    const oldTitle = "diff gates share parseBaseArg instead of local --base parsers";
    const newTitle =
      "diff gates share the base parser (parseBaseArg/parseBaseCli) instead of local --base parsers";
    writeFileSync(
      join(dir, "tests-ack-r1-rev1.md"),
      `- [x] ${file}::${oldTitle} — 删掉模块清单断言后此用例变红\n`,
    );
    const diff = [
      "@@ -366,3 +366,4 @@",
      `-test("${oldTitle}", () => {`,
      `+test("${newTitle}", () => {`,
      "+  assert.match(source, /parseBaseArg|parseBaseCli/);",
      " });",
    ].join("\n");
    writeFileSync(join(dir, `${safeSnapshotName(file)}-r2-rev1.diff`), diff);
    const priorCheckedKeys = collectCheckedTestAckKeys(dir);
    assert.deepEqual(priorCheckedKeys, new Set([`${file}::${oldTitle}`]));
    const result = collectNewTests([file], dir, "r2", 1, { priorCheckedKeys });
    assert.deepEqual(result.cases, [
      { file, name: newTitle, renameOnly: true, renamedFrom: oldTitle },
    ]);
    const ackPath = join(dir, "tests-ack-r2-rev1.md");
    writeTestsAckTemplate(ackPath, "r2", 1, result.cases);
    const ackText = readFileSync(ackPath, "utf8");
    assert.match(ackText, /\[x\].*base parser.*既有用例仅改名（旧标题/);
    assert.deepEqual(validateTestsAck(ackText, result.cases).missing, []);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("scopes auto-discovery ignores stale scopes.json from another session", () => {
  const dir = mkdtempSync(join(tmpdir(), "adl-review-scopes-session-"));
  try {
    const outDir = join(dir, "out");
    mkdirSync(outDir);
    writeFileSync(join(outDir, "scopes.json"), JSON.stringify({ old: ["a/**"] }));
    assert.equal(resolveAutoScopesFile(outDir, dir, { OPENCODE_SESSION_ID: "session-a" }), null);
    writeFileSync(join(outDir, "scopes.meta.json"), JSON.stringify({ sessionId: "session-b" }));
    assert.equal(resolveAutoScopesFile(outDir, dir, { OPENCODE_SESSION_ID: "session-a" }), null);
    writeFileSync(join(outDir, "scopes.meta.json"), JSON.stringify({ sessionId: "session-a" }));
    assert.equal(
      resolveAutoScopesFile(outDir, dir, { OPENCODE_SESSION_ID: "session-a" }),
      join(outDir, "scopes.json"),
    );
    // 无 session env（旧环境/单测）保持兼容，可显式 --scopes 覆盖。
    assert.equal(resolveAutoScopesFile(outDir, dir, {}), join(outDir, "scopes.json"));
    const repoScopes = join(dir, ".review-scopes.json");
    writeFileSync(repoScopes, JSON.stringify({ repo: ["**"] }));
    writeFileSync(join(outDir, "scopes.meta.json"), JSON.stringify({ sessionId: "session-b" }));
    assert.equal(
      resolveAutoScopesFile(outDir, dir, { OPENCODE_SESSION_ID: "session-a" }),
      repoScopes,
    );
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("rejects --scopes pointing at the snapshot-owned scopes.json", () => {
  const repoRoot = fileURLToPath(new URL("../..", import.meta.url));
  const script = fileURLToPath(new URL("./review-snapshot.mjs", import.meta.url));
  const outDir = join(repoRoot, ".review-diffs");
  assert.equal(
    scopesInputTargetsSnapshotScopesFile(".review-diffs/scopes.json", outDir, repoRoot),
    true,
  );
  assert.equal(
    scopesInputTargetsSnapshotScopesFile(join(outDir, "scopes.json"), outDir, repoRoot),
    true,
  );
  assert.equal(scopesInputTargetsSnapshotScopesFile('{"a":["**"]}', outDir, repoRoot), false);
  assert.equal(scopesInputTargetsSnapshotScopesFile("../scopes.json", outDir, repoRoot), false);
  const result = spawnSync(
    process.execPath,
    [
      script,
      "--base",
      "definitely-not-a-ref",
      "--rev",
      "2",
      "--scopes",
      ".review-diffs/scopes.json",
    ],
    { cwd: repoRoot, encoding: "utf8" },
  );
  assert.notEqual(result.status, 0);
  assert.match(result.stderr, /--scopes must not point at/);
  assert.doesNotMatch(result.stderr, /rev-parse --verify definitely-not-a-ref failed/);
});

test("tests ack blocks until every new case names the red-on-removal line", () => {
  const cases = [
    { file: "a.test.ts", name: "first" },
    { file: "a.test.ts", name: "second" },
  ];
  assert.equal(validateTestsAck("", cases).ok, false);
  assert.deepEqual(validateTestsAck("- [x] a.test.ts::first — 删掉 X 后变红", cases).missing, [
    cases[1],
  ]);

  const dir = mkdtempSync(join(tmpdir(), "adl-review-tests-"));
  try {
    const ackPath = join(dir, "tests-ack-r1-rev1.md");
    writeTestsAckTemplate(ackPath, "r1", 1, cases);
    assert.match(readFileSync(ackPath, "utf8"), /\[ \] a\.test\.ts::first/);
    writeFileSync(ackPath, "- [x] a.test.ts::first — 删掉 X 后变红\n");
    writeTestsAckTemplate(ackPath, "r1", 2, cases);
    const text = readFileSync(ackPath, "utf8");
    assert.match(text, /\[x\] a\.test\.ts::first — 删掉 X 后变红/);
    assert.match(text, /\[ \] a\.test\.ts::second/);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("tests ack carries checked evidence for titles containing spaces", () => {
  const cases = [
    { file: "ClipboardItemViewer.test.tsx", name: "opens a small image at actual pixels" },
  ];
  const dir = mkdtempSync(join(tmpdir(), "adl-review-tests-"));
  try {
    const ackPath = join(dir, "tests-ack-r1-rev1.md");
    writeTestsAckTemplate(ackPath, "r1", 1, cases);
    const checked =
      "- [x] ClipboardItemViewer.test.tsx::opens a small image at actual pixels — 删掉 imageStyle 后此用例变红";
    writeFileSync(ackPath, `${checked}\n`);

    assert.deepEqual(parseTestsAckLine(checked), {
      checked: true,
      key: "ClipboardItemViewer.test.tsx::opens a small image at actual pixels",
      evidence: "删掉 imageStyle 后此用例变红",
    });

    // 下一轮重写模板时必须沿用已勾选行与证据（旧实现用 \S+ 会把 key 截到第一个空格）。
    writeTestsAckTemplate(ackPath, "r1", 2, cases);
    const text = readFileSync(ackPath, "utf8");
    assert.match(
      text,
      /\[x\] ClipboardItemViewer\.test\.tsx::opens a small image at actual pixels — 删掉 imageStyle 后此用例变红/,
    );
    assert.equal(validateTestsAck(text, cases).ok, true);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("parses the new escape hatches", () => {
  const options = parseArgs(["--rev", "3", "--allow-untracked", "--allow-claims", "--allow-tests"]);
  assert.equal(options.rev, 3);
  assert.equal(options.allowUntracked, true);
  assert.equal(options.allowClaims, true);
  assert.equal(options.allowTests, true);
  assert.equal(options.excludeGenerated, false);
  assert.equal(options.verbose, false);
  assert.equal(parseArgs(["--verbose"]).verbose, true);
});

test("recognizes generated artifacts and honors --exclude-generated", () => {
  assert.equal(isGeneratedArtifact("adlo/rune-app/src/a.generated.ts"), true);
  assert.equal(isGeneratedArtifact("adlo/rune-app/src/a.generated.css"), true);
  assert.equal(isGeneratedArtifact("adlo/rune-app/src/shared/generated/types.ts"), true);
  assert.equal(isGeneratedArtifact("adlo/rune-app/src/shared/ipc-types.generated.ts"), true);
  assert.equal(
    isGeneratedArtifact("adlo/rune-app/src/app/features/about/thirdPartyNotices.ts"),
    false,
  );
  assert.equal(
    isGeneratedArtifact("adlo/rune-app/src/app/features/about/thirdPartyNotices.generated.test.ts"),
    false,
  );
  assert.equal(isGeneratedArtifact("adlo/rune-app/src/a.generated.tsx"), true);
  assert.equal(parseArgs(["--exclude-generated"]).excludeGenerated, true);
});

test("requires an [x] acknowledgement per claim", () => {
  const hints = [
    { file: "src/a.ts", line: 12, text: "// always true" },
    { file: "src/b.ts", line: 4, text: "// never changes" },
  ];

  assert.deepEqual(validateClaimAck("", hints).missing, hints);
  assert.deepEqual(validateClaimAck("- [ ] src/a.ts:12 — pending", hints).missing, hints);
  assert.deepEqual(
    validateClaimAck(
      ["- [x] src/a.ts:12 — verified by test", "- [x] src/b.ts:4 — reworded"].join("\n"),
      hints,
    ),
    { ok: true, missing: [] },
  );
  assert.deepEqual(validateClaimAck("- [x] src/a.ts:12 — verified by test", hints).missing, [
    hints[1],
  ]);
});

test("collects absolute and numeric claims with new-file line numbers", () => {
  const dir = mkdtempSync(join(tmpdir(), "adl-review-snapshot-"));
  const file = "adlo/rune-app/src/foo.ts";
  try {
    writeFileSync(
      join(dir, `${safeSnapshotName(file)}-r1-rev5.diff`),
      [
        "@@ -1,0 +10,3 @@",
        "+// 永远只刷新当前工作区",
        "+// 现在有 3 个入口",
        "+const value = 1;",
      ].join("\n"),
    );
    const result = collectClaimHints([file], dir, "r1", 5);
    assert.equal(result.count, 2);
    assert.deepEqual(
      result.hints.map((hit) => [hit.line, hit.kind]),
      [
        [10, "absolute"],
        [11, "numeric"],
      ],
    );
    const body = readFileSync(join(dir, "claims-r1-rev5.md"), "utf8");
    assert.match(body, /绝对断言/);
    assert.match(body, /数字断言/);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("collects Chinese universal-quantifier claims (所有…都 / 全部…都)", () => {
  const dir = mkdtempSync(join(tmpdir(), "adl-review-snapshot-"));
  const file = "adlo/rune-app/src/foo.ts";
  try {
    writeFileSync(
      join(dir, `${safeSnapshotName(file)}-r1-rev9.diff`),
      [
        "@@ -1,0 +1,3 @@",
        "+// 所有可见列表都会过滤掉隐藏工作区",
        "+// 全部入口都在这里",
        "+// 遍历所有工作区",
      ].join("\n"),
    );
    const result = collectClaimHints([file], dir, "r1", 9);
    assert.deepEqual(
      result.hints.map((hit) => hit.line),
      [1, 2],
    );
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("clears stale claims and ack files when a regenerated rev has no claims", () => {
  const dir = mkdtempSync(join(tmpdir(), "adl-review-snapshot-"));
  const file = "adlo/rune-app/src/foo.ts";
  try {
    writeFileSync(
      join(dir, `${safeSnapshotName(file)}-r2-rev6.diff`),
      "@@ -1,0 +1,1 @@\n+const v = 1;",
    );
    writeFileSync(join(dir, "claims-r2-rev6.md"), "stale");
    writeFileSync(join(dir, "claims-ack-r2-rev6.md"), "stale");
    const result = collectClaimHints([file], dir, "r2", 6);
    assert.equal(result.count, 0);
    assert.equal(existsSync(join(dir, "claims-r2-rev6.md")), false);
    assert.equal(existsSync(join(dir, "claims-ack-r2-rev6.md")), false);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("ack template carries forward claims with identical text from a prior rev", () => {
  const dir = mkdtempSync(join(tmpdir(), "adl-review-snapshot-"));
  const ackPath = join(dir, "claims-ack-r1-rev8.md");
  try {
    // 模拟上一 rev 的 ack：同文案被勾选、行号改过（代码插入行位移 +1）
    writeFileSync(
      join(dir, "claims-ack-r1-rev7.md"),
      "# Claims ack — rev7\n\n- [x] src/a.ts:30 — // always follows through even off the happy path\n",
    );
    writeClaimAckTemplate(ackPath, "r1", 8, [
      {
        file: "src/a.ts",
        line: 31,
        text: "// always follows through even off the happy path",
      },
      { file: "src/b.ts", line: 4, text: "// 3 个入口" },
    ]);
    const text = readFileSync(ackPath, "utf8");
    assert.match(text, /\[x\] src\/a\.ts:31/);
    assert.match(text, /\[ \] src\/b\.ts:4/);
    assert.match(text, /carried over/);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("ack template carries forward a checked key even when evidence text differs", () => {
  const dir = mkdtempSync(join(tmpdir(), "adl-review-snapshot-"));
  const ackPath = join(dir, "claims-ack-r1-rev9.md");
  try {
    // 2026-11-15 实测：上一 rev 勾选时写的是解释性证据（不是断言原文），
    // 旧实现只比对证据文本 → identical claims 仍被重写为未勾选。
    writeFileSync(
      join(dir, "claims-ack-r1-rev8.md"),
      "# Claims ack — rev8\n\n- [x] src/a.ts:31 — 结构修复；该竞态无公共 API 可达路径，按注释记录\n",
    );
    writeClaimAckTemplate(ackPath, "r1", 9, [
      { file: "src/a.ts", line: 31, text: "// always carries ownership" },
    ]);
    const text = readFileSync(ackPath, "utf8");
    assert.match(text, /\[x\] src\/a\.ts:31/);
    assert.match(text, /carried over/);
    assert.match(text, /结构修复；该竞态无公共 API 可达路径/);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("ack template carries a checked claim across phases (r1 → r2)", () => {
  const dir = mkdtempSync(join(tmpdir(), "adl-review-snapshot-"));
  const ackPath = join(dir, "claims-ack-r2-rev1.md");
  try {
    // R1 已逐条确认过的同一断言（行号因修改位移），R2 不应要求重抄。
    writeFileSync(
      join(dir, "claims-ack-r1-rev2.md"),
      "# Claims ack — rev2\n\n- [x] src/gemm.rs:230 — The wasm SIMD128 kernel is the target's own code path, so it always runs.\n",
    );
    writeClaimAckTemplate(ackPath, "r2", 1, [
      {
        file: "src/gemm.rs",
        line: 232,
        text: "The wasm SIMD128 kernel is the target's own code path, so it always runs.",
      },
    ]);
    const text = readFileSync(ackPath, "utf8");
    assert.match(text, /\[x\] src\/gemm\.rs:232/);
    assert.match(text, /carried over/);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("ack template appends newly collected claims without losing checked ones", () => {
  const dir = mkdtempSync(join(tmpdir(), "adl-review-snapshot-"));
  const ackPath = join(dir, "claims-ack-r1-rev7.md");
  try {
    writeFileSync(ackPath, "# Claims ack — rev7\n\n- [x] src/a.ts:12 — verified by test\n");
    writeClaimAckTemplate(ackPath, "r1", 7, [
      { file: "src/a.ts", line: 12, text: "// always" },
      { file: "src/b.ts", line: 4, text: "// 3 个入口" },
    ]);
    const text = readFileSync(ackPath, "utf8");
    assert.match(text, /\[x\] src\/a\.ts:12/);
    assert.match(text, /\[ \] src\/b\.ts:4/);
    assert.equal(text.match(/src\/a\.ts:12/g)?.length, 1);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("parses --scopes and --allow-unowned", () => {
  const options = parseArgs(["--rev", "4", "--scopes", "scopes.json", "--allow-unowned"]);
  assert.equal(options.scopes, "scopes.json");
  assert.equal(options.allowUnowned, true);
  assert.equal(parseArgs(["--rev", "4"]).allowUnowned, false);
});

test("parses --phase and defaults to r1", () => {
  assert.equal(parseArgs([]).phase, "r1");
  assert.equal(parseArgs(["--phase", "r2"]).phase, "r2");
  assert.throws(() => parseArgs(["--phase", "r3"]), /--phase must be r1 or r2/);
});

test("suggests directory globs for unowned review files", () => {
  assert.deepEqual(
    suggestScopeGlobs([
      "adlo/rune-app/src/app/i18n/__tests__/keys.test.ts",
      "adlo/rune-app/src/app/i18n/__tests__/other.test.ts",
      "adlo/rune-app/src/styles/tokens.css",
    ]),
    ["adlo/rune-app/src/app/i18n/__tests__/**", "adlo/rune-app/src/styles/**"],
  );
  assert.deepEqual(JSON.parse(suggestScopeSnippet([".husky/pre-commit"])), {
    "additional-scope": [".husky/**"],
  });
  assert.equal(suggestScopeSnippet([]), null);
});

test("parses inline review scopes JSON", () => {
  const value = JSON.stringify({ browser: ["adlo/crates/browser/**"] });
  assert.deepEqual(parseScopesInput(value, process.cwd()), {
    browser: ["adlo/crates/browser/**"],
  });
});

test("reads review scopes from a JSON file", () => {
  const dir = mkdtempSync(join(tmpdir(), "adl-review-scopes-"));
  const file = join(dir, "scopes.json");
  try {
    writeFileSync(file, JSON.stringify({ "rune-app": ["adlo/rune-app/**"] }), "utf8");
    assert.deepEqual(parseScopesInput(file, process.cwd()), {
      "rune-app": ["adlo/rune-app/**"],
    });
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("resolves repository-relative review scopes files", () => {
  const dir = mkdtempSync(join(tmpdir(), "adl-review-scopes-"));
  try {
    writeFileSync(join(dir, "scopes.json"), JSON.stringify({ browser: ["adlo/crates/**"] }));
    assert.deepEqual(parseScopesInput("scopes.json", dir), {
      browser: ["adlo/crates/**"],
    });
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("prefers an existing scopes file even when its name starts with a brace", () => {
  const dir = mkdtempSync(join(tmpdir(), "adl-review-scopes-"));
  try {
    writeFileSync(join(dir, "{scopes}.json"), JSON.stringify({ "rune-app": ["adlo/rune-app/**"] }));
    assert.deepEqual(parseScopesInput("{scopes}.json", dir), {
      "rune-app": ["adlo/rune-app/**"],
    });
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("rejects malformed inline review scopes JSON", () => {
  assert.throws(() => parseScopesInput('{"browser":', process.cwd()), /invalid --scopes JSON/);
});

test("rejects valid JSON that is not a scopes object", () => {
  for (const value of ["[]", "null", '"text"', "0"]) {
    assert.throws(() => parseScopesInput(value, process.cwd()), /must be a JSON object/);
  }
});

test("CLI validates inline scopes before resolving the base ref", () => {
  const script = fileURLToPath(new URL("./review-snapshot.mjs", import.meta.url));
  const result = spawnSync(
    process.execPath,
    [script, "--base", "definitely-not-a-ref", "--rev", "2", "--scopes", "[]"],
    { encoding: "utf8" },
  );
  assert.notEqual(result.status, 0);
  assert.match(result.stderr, /--scopes must be a JSON object/);
  assert.doesNotMatch(result.stderr, /rev-parse --verify definitely-not-a-ref failed/);
});

test("CLI accepts inline and file scopes before resolving the base ref", () => {
  const script = fileURLToPath(new URL("./review-snapshot.mjs", import.meta.url));
  const dir = mkdtempSync(join(tmpdir(), "adl-review-scopes-"));
  const file = join(dir, "{scopes}.json");
  try {
    writeFileSync(file, JSON.stringify({ browser: ["adlo/crates/**"] }));
    for (const scopes of [JSON.stringify({ browser: ["adlo/crates/**"] }), file]) {
      const result = spawnSync(
        process.execPath,
        [script, "--base", "definitely-not-a-ref", "--rev", "2", "--scopes", scopes],
        { encoding: "utf8" },
      );
      assert.notEqual(result.status, 0);
      assert.match(result.stderr, /rev-parse --verify definitely-not-a-ref failed/);
      assert.doesNotMatch(result.stderr, /failed to read --scopes|invalid --scopes JSON/);
    }
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("CLI invalid base does not create output directory or scopes files", () => {
  const script = fileURLToPath(new URL("./review-snapshot.mjs", import.meta.url));
  const dir = mkdtempSync(join(tmpdir(), "adl-review-snapshot-nobase-"));
  try {
    const outDir = join(dir, "out");
    const result = spawnSync(
      process.execPath,
      [
        script,
        "--base",
        "definitely-not-a-ref",
        "--rev",
        "2",
        "--scopes",
        JSON.stringify({ browser: ["adlo/crates/**"] }),
        "--out",
        outDir,
      ],
      { encoding: "utf8" },
    );
    assert.notEqual(result.status, 0);
    assert.match(result.stderr, /rev-parse --verify definitely-not-a-ref failed/);
    assert.equal(existsSync(outDir), false, "invalid base must not create out dir/scopes.json");
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("scope patterns match exact, directory, and glob paths", () => {
  assert.equal(matchesScopePattern("a/b.ts", "a/b.ts"), true);
  assert.equal(matchesScopePattern("a/b.ts", "a/**"), true);
  assert.equal(matchesScopePattern("a/b.ts", "a/*.ts"), true);
  assert.equal(matchesScopePattern("a/b/c.ts", "a/*.ts"), false);
  assert.equal(matchesScopePattern("a/b.ts", "b.ts"), false);
});

test("scope ownership reports duplicates and unowned files", () => {
  const result = buildScopeOwnership(["a/one.ts", "a/two.ts", "b/three.ts", "c/four.ts"], {
    first: ["a/**"],
    second: ["a/two.ts", "b/*.ts"],
  });
  assert.deepEqual(result.duplicates, [{ file: "a/two.ts", scopes: ["first", "second"] }]);
  assert.deepEqual(result.unowned, ["c/four.ts"]);
  assert.deepEqual(
    result.entries.map(({ scope }) => scope),
    ["first", "second"],
  );
});

test("built-in default scopes cover new files and skip empty scopes", () => {
  const result = buildDefaultScopeOwnership([
    "adlo/crates/adl-logging/src/perf_telemetry.rs",
    "adlo/scripts/review-red-proof.mjs",
    "adlo/rune-app/src/lib.rs",
    "adlo/resources/env-baseline.json",
    "adlo/crates/server/src/main.rs",
    "adlo/.cargo/config.toml",
  ]);
  assert.deepEqual(result.duplicates, []);
  assert.deepEqual(result.unowned, []);
  assert.deepEqual(
    result.entries.map(({ scope, files }) => [scope, files]),
    [
      ["telemetry", ["adlo/crates/adl-logging/src/perf_telemetry.rs"]],
      ["scripts", ["adlo/scripts/review-red-proof.mjs"]],
      ["rune-app", ["adlo/rune-app/src/lib.rs"]],
      ["resources", ["adlo/resources/env-baseline.json"]],
      ["rust", ["adlo/crates/server/src/main.rs"]],
      ["repo", ["adlo/.cargo/config.toml"]],
    ],
  );
});

test("ack template keeps the human-written evidence on an already-checked claim", () => {
  const dir = mkdtempSync(join(tmpdir(), "adl-review-snapshot-"));
  const ackPath = join(dir, "claims-ack-r1-rev7.md");
  try {
    // 2026-11-14 retro：重写模板曾把「证据：…」覆写成断言原文，审查方看不到放行理由
    writeFileSync(
      ackPath,
      "# Claims ack — rev7\n\n- [x] src/a.ts:12 — 证据：deletion run made this assertion red first\n",
    );
    writeClaimAckTemplate(ackPath, "r1", 7, [
      { file: "src/a.ts", line: 12, text: "// always" },
      { file: "src/b.ts", line: 4, text: "// 3 个入口" },
    ]);
    const text = readFileSync(ackPath, "utf8");
    assert.match(text, /\[x\] src\/a\.ts:12 — 证据：deletion run made this assertion red first/);
    assert.doesNotMatch(text, /\[x\] src\/a\.ts:12 — \/\/ always\n/);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});
