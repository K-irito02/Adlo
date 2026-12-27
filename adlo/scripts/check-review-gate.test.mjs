import { describe, it } from "node:test";
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdirSync, mkdtempSync, rmSync, utimesSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import {
  evaluateArchiveGate,
  evaluateExitGate,
  evaluateP5LedgerGate,
  evaluateProgressCompletionGate,
  evaluateR1ZeroGate,
  evaluateSnapshotFreshness,
  extractP5LedgerItems,
  extractP5LedgerRows,
  filterEntriesByManifestScopes,
  filterEntriesByScopes,
  findLatestProgressFile,
  hasP3P4Approval,
  latestR1Reports,
  latestSnapshotEntries,
  readArchiveScopes,
  readReportEntries,
  readSnapshotEntries,
  scopesFromManifest,
} from "./check-review-gate.mjs";

const reportText = (conclusion) =>
  `## 范围\n\n- test\n\n## 上轮问题关闭情况\n\n- 无\n\n## 新增发现\n\n- 无\n\n## 结论\n\n- 需修复项：${conclusion}\n`;

const report = (scope, rev, conclusion) => ({
  name: `${scope}-r1-rev${rev}-report.md`,
  text: reportText(conclusion),
});

const r2report = (scope, rev, conclusion) => ({
  name: `${scope}-r2-rev${rev}-report.md`,
  text: reportText(conclusion),
});

describe("check-review-gate", () => {
  it("picks the numeric-latest rev per scope (rev10 > rev9)", () => {
    const latest = latestR1Reports([
      { name: "tree-menus-r1-rev9-report.md", text: "" },
      { name: "tree-menus-r1-rev10-report.md", text: "" },
      { name: "favicon-r1-rev2-report.md", text: "" },
    ]);
    assert.deepEqual(
      latest.map(({ scope, rev }) => `${scope}@${rev}`),
      ["favicon@2", "tree-menus@10"],
    );
  });

  it("passes only when every scope's latest report says 需修复项：0", () => {
    const result = evaluateR1ZeroGate([
      report("favicon", 7, 0),
      report("tree-menus", 7, "0（本轮零问题）"),
    ]);
    assert.equal(result.ok, true);
    assert.deepEqual(result.failing, []);
  });

  it("fails when one scope's latest report is non-zero", () => {
    const result = evaluateR1ZeroGate([report("favicon", 7, 0), report("tree-menus", 7, 2)]);
    assert.equal(result.ok, false);
    assert.deepEqual(result.failing, [{ scope: "tree-menus", rev: 7 }]);
  });

  it("rejects malformed counts that merely start with zero", () => {
    for (const conclusion of ["0.5", "0/1", "0abc", "00", "0e0"]) {
      const result = evaluateR1ZeroGate([report("tree-menus", 7, conclusion)]);
      assert.equal(result.ok, false, `expected ${conclusion} to fail`);
      assert.deepEqual(result.failing, [{ scope: "tree-menus", rev: 7 }]);
    }
  });

  it("ignores older revs when the latest is zero", () => {
    const result = evaluateR1ZeroGate([report("favicon", 6, 3), report("favicon", 7, 0)]);
    assert.equal(result.ok, true);
  });

  it("fails with no reports (nothing to prove R1 is zero)", () => {
    const result = evaluateR1ZeroGate([]);
    assert.equal(result.ok, false);
    assert.deepEqual(result.scopes, []);
  });

  it("only accepts R1 report names; the old <scope>-rev name is ignored", () => {
    const result = evaluateR1ZeroGate([{ name: "core-rev3-report.md", text: "需修复项：0" }]);
    assert.equal(result.ok, false);
    assert.deepEqual(result.scopes, []);
  });

  it("rejects a report that is structurally incomplete even when it says zero", () => {
    const malformed = {
      name: "favicon-r1-rev7-report.md",
      text: "## 范围\n\n- test\n\n## 结论\n\n- 需修复项：0\n",
    };
    const result = evaluateR1ZeroGate([malformed]);
    assert.equal(result.ok, false);
    assert.deepEqual(result.failing, []);
    assert.equal(result.invalid.length, 1);
    assert.ok(result.invalid[0].errors.some((error) => error.includes("新增发现")));
  });

  it("rejects an untouched skeleton whose conclusion is still 未填写", () => {
    const skeleton = {
      name: "favicon-r1-rev1-report.md",
      text: reportText("未填写（填 0 或实际发现数）"),
    };
    const result = evaluateR1ZeroGate([skeleton]);
    assert.equal(result.ok, false);
    assert.deepEqual(result.failing, [{ scope: "favicon", rev: 1 }]);
  });
});

describe("P4 exit gate", () => {
  it("passes only when both R1 and R2 latest rounds are zero", () => {
    const result = evaluateExitGate([
      report("favicon", 5, 0),
      report("notices", 5, 0),
      r2report("cleanup", 2, 0),
    ]);
    assert.equal(result.ok, true);
    assert.deepEqual(result.r2.scopes, [{ scope: "cleanup", rev: 2 }]);
  });

  it("blocks when R2 was never dispatched", () => {
    const result = evaluateExitGate([report("favicon", 5, 0)]);
    assert.equal(result.ok, false);
    assert.equal(result.r1.ok, true);
    assert.equal(result.r2.ok, false);
    assert.deepEqual(result.r2.scopes, []);
  });

  it("blocks when the latest R2 round still has findings", () => {
    const result = evaluateExitGate([
      report("favicon", 5, 0),
      r2report("cleanup", 1, 3),
      r2report("cleanup", 2, 1),
    ]);
    assert.equal(result.ok, false);
    assert.deepEqual(result.r2.failing, [{ scope: "cleanup", rev: 2 }]);
  });

  it("blocks when R1 regressed after the pre-R2 gate", () => {
    const result = evaluateExitGate([report("notices", 6, 2), r2report("cleanup", 1, 0)]);
    assert.equal(result.ok, false);
    assert.deepEqual(result.r1.failing, [{ scope: "notices", rev: 6 }]);
  });

  it("ignores R1 report names when evaluating the R2 side", () => {
    const result = evaluateExitGate([report("favicon", 5, 0), r2report("cleanup", 1, 0)]);
    assert.deepEqual(result.r2.scopes, [{ scope: "cleanup", rev: 1 }]);
  });
});

describe("P5 ledger gate", () => {
  const reportWithNotes = (scope, rev, notes) => ({
    name: `${scope}-r1-rev${rev}-report.md`,
    text: `${reportText(0)}\n## 记录不修\n\n${notes}\n`,
  });
  const emptyLedger = [
    "## P5 待办台账（P4 发现、留待 P5）",
    "",
    "| 来源 | 文件:行 | 修法 | 状态 |",
    "| ---- | ------- | ---- | ---- |",
  ].join("\n");

  it("extracts canonical P5 ledger lines only from the latest report per scope", () => {
    const items = extractP5LedgerItems([
      reportWithNotes("favicon", 4, "- P5 台账：old item"),
      reportWithNotes("favicon", 5, "- P5 台账：ADR-0005 → 更新 WSL 说明"),
      reportWithNotes("cleanup", 1, "- P5 台账：terminal.md → 补影响面索引"),
    ]);
    assert.deepEqual(items, [
      { scope: "cleanup", rev: 1, item: "terminal.md → 补影响面索引" },
      { scope: "favicon", rev: 5, item: "ADR-0005 → 更新 WSL 说明" },
    ]);
  });

  it("passes when reports have no P5 ledger items even if the progress table is empty", () => {
    const result = evaluateP5LedgerGate(
      [reportWithNotes("favicon", 5, "- 无需 P5（代码范围）")],
      emptyLedger,
    );
    assert.equal(result.ok, true);
    assert.deepEqual(result.items, []);
  });

  it("blocks exit when reports carry P5 ledger items and the progress table is empty or missing", () => {
    const entries = [reportWithNotes("favicon", 5, "- P5 台账：ADR-0005 → 更新 WSL 说明")];
    const blocked = evaluateP5LedgerGate(entries, emptyLedger);
    assert.equal(blocked.ok, false);
    assert.equal(blocked.items.length, 1);
    assert.equal(evaluateP5LedgerGate(entries, "").ok, false);
    assert.equal(extractP5LedgerRows("").length, 0);
  });

  it("passes when the progress P5 ledger table has a data row", () => {
    const filled = [emptyLedger, "| R1 rev2 rust | ADR-0005 | 更新 WSL 说明 | 已完成 |"].join("\n");
    assert.equal(extractP5LedgerRows(filled).length, 1);
    const result = evaluateP5LedgerGate(
      [reportWithNotes("favicon", 5, "- P5 台账：ADR-0005 → 更新 WSL 说明")],
      filled,
    );
    assert.equal(result.ok, true);
    assert.equal(result.rows.length, 1);
  });

  it("accepts both canonical P5 and legacy Phase 5 ledger headings", () => {
    const entries = [reportWithNotes("favicon", 5, "- P5 台账：ADR-0005 → 更新 WSL 说明")];
    for (const heading of [
      "## P5 待办台账（Phase 4 发现、留待 P5）",
      "## Phase 5 待办台账（Phase 4 发现、留待 P5）",
    ]) {
      const filled = [
        heading,
        "",
        "| 来源 | 文件:行 | 修法 | 状态 |",
        "| ---- | ------- | ---- | ---- |",
        "| R1 rev2 rust | ADR-0005 | 更新 WSL 说明 | 已完成 |",
      ].join("\n");
      assert.equal(extractP5LedgerRows(filled).length, 1, heading);
      assert.equal(evaluateP5LedgerGate(entries, filled).ok, true, heading);
    }
  });
});

describe("P6 progress completion gate", () => {
  it("passes when selected items are checked and template fields are filled", () => {
    const completed = [
      "# 进度",
      "",
      "## 事项",
      "",
      "### [x] C1：完成项",
      "",
      "- 状态：已完成 | 类型：performance",
      "- 决策（grilling 已定）：Q3=B，已落地 `abc1234`",
      "- TDD 证据（red → green）：red 失败；green 通过",
      "- 落地提交 / 关键文件：`abc1234`；`src/lib.rs`",
      "- 验证：",
      "  - 命令：`cargo test`",
      "  - 时间：2026-12-27",
    ].join("\n");
    assert.deepEqual(evaluateProgressCompletionGate(completed), { ok: true, issues: [] });
  });

  it("flags unchecked headings, pending statuses, and unfilled placeholders with line numbers", () => {
    const draft = [
      "# 进度",
      "",
      "## 事项",
      "",
      "### [ ] C1：未完成项",
      "",
      "- 状态：待处理 | 类型：performance",
      "- 规格 / 工单（Matt 流程）：待定",
      "- TDD 证据（red → green 命令 / 结果）：待实施",
      "- 落地提交 / 关键文件：待实施（预计 `src/lib.rs`）",
      "  - 命令：待实施",
    ].join("\n");
    const result = evaluateProgressCompletionGate(draft);
    assert.equal(result.ok, false);
    assert.deepEqual(
      result.issues.map((issue) => issue.line),
      [5, 7, 8, 9, 10, 11],
    );
    assert.deepEqual(
      result.issues.map((issue) => issue.reason),
      [
        "unchecked item heading ([ ])",
        "pending item status",
        "unfilled template placeholder",
        "unfilled template placeholder",
        "unfilled template placeholder",
        "unfilled template placeholder",
      ],
    );
  });
});

describe("P6 archive gate", () => {
  it("passes when every latest R1/R2 report exists in the archive", () => {
    const snapshots = [report("favicon", 5, 0), r2report("cleanup", 2, 0)];
    const result = evaluateArchiveGate(snapshots, snapshots);
    assert.equal(result.ok, true);
    assert.deepEqual(result.missing, []);
  });

  it("fails when the archive is missing the latest rev", () => {
    const snapshots = [report("favicon", 6, 0), r2report("cleanup", 2, 0)];
    const archive = [report("favicon", 5, 0), r2report("cleanup", 2, 0)];
    const result = evaluateArchiveGate(snapshots, archive);
    assert.equal(result.ok, false);
    assert.deepEqual(result.missing, ["favicon-r1-rev6-report.md"]);
  });

  it("falls back to the archive itself after .review-diffs is deleted", () => {
    const archive = [report("favicon", 5, 0), r2report("cleanup", 2, 0)];
    assert.equal(evaluateArchiveGate([], archive).ok, true);
    assert.equal(evaluateArchiveGate([], []).ok, false);
  });

  it("requires both an R1 and an R2 report in the archive", () => {
    const onlyR1 = [report("favicon", 5, 0)];
    assert.equal(evaluateArchiveGate([], onlyR1).ok, false);
  });

  it("matches deepening final reports using their phase and revision", () => {
    const snapshots = [report("deepening-round", 3, 0), r2report("deepening-round", 2, 0)];
    const archive = snapshots.map((entry) => ({
      ...entry,
      name: entry.name.replace("-report.md", ".md"),
    }));
    assert.equal(evaluateArchiveGate(snapshots, archive).ok, true);
    assert.deepEqual(evaluateArchiveGate(snapshots, archive.slice(1)).missing, [
      "deepening-round-r1-rev3-report.md",
    ]);
  });
});

describe("P3→P4 approval gate", () => {
  it("accepts the explicit approval marker", () => {
    assert.equal(hasP3P4Approval("# 进度\n\n- P3→P4 用户批准：是（2026-11-17）\n"), true);
  });

  it("accepts an explicit direct-to-close authorization", () => {
    assert.equal(hasP3P4Approval("- P3→P4 用户批准：不需要（用户已授权直接收尾）"), true);
  });

  it("rejects pending / missing markers", () => {
    assert.equal(hasP3P4Approval("- P3→P4 用户批准：待定"), false);
    assert.equal(hasP3P4Approval("# 进度\n\n- 状态：进行中\n"), false);
  });
});

describe("snapshot freshness", () => {
  /**
   * 用真实临时文件 + 真实 `git hash-object` 验证：这里要证明的是「快照记录的
   * blob 与工作区当前内容是否一致」，mock 掉 hash 计算就等于什么都没测。
   */
  const repoRoot = execFileSync("git", ["rev-parse", "--show-toplevel"], {
    encoding: "utf8",
  }).trim();
  const relFile = path.join("adlo", "scripts", "check-review-gate.mjs");

  it("reads the target path and blob out of a snapshot diff", () => {
    const dir = mkdtempSync(path.join(tmpdir(), "review-gate-"));
    try {
      const blob = execFileSync("git", ["hash-object", "--", relFile], {
        encoding: "utf8",
        cwd: repoRoot,
      }).trim();
      writeFileSync(
        path.join(dir, "adlo_scripts_check-review-gate.mjs-r1-rev2.diff"),
        [
          "diff --git a/adlo/scripts/check-review-gate.mjs b/adlo/scripts/check-review-gate.mjs",
          `index aaaaaaaa..${blob} 100644`,
          "--- a/adlo/scripts/check-review-gate.mjs",
          "+++ b/adlo/scripts/check-review-gate.mjs",
          "@@ -1 +1 @@",
          "+// x",
        ].join("\n"),
      );
      const entries = readSnapshotEntries(dir);
      assert.equal(entries.length, 1);
      assert.equal(entries[0].file, relFile.replace(/\\/g, "/"));
      assert.equal(entries[0].base, blob);
      assert.equal(entries[0].phase, "r1");
      assert.equal(entries[0].rev, 2);
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  });

  it("reads deleted-file snapshot path and supersedes the older diff", () => {
    const dir = mkdtempSync(path.join(tmpdir(), "review-gate-delete-"));
    try {
      const file = "adlo/frontend/src/app/features/browser/useBrowserContextMenu.ts";
      const safe = file.replace(/[/.]/g, "_");
      writeFileSync(
        path.join(dir, `${safe}-r2-rev2.diff`),
        [
          `diff --git a/${file} b/${file}`,
          "index 40945c006..b1ba9979d 100644",
          `--- a/${file}`,
          `+++ b/${file}`,
          "@@ -23 +23 @@",
          "-old",
          "+new",
        ].join("\n"),
      );
      writeFileSync(
        path.join(dir, `${safe}-r2-rev3.diff`),
        [
          `diff --git a/${file} b/${file}`,
          "deleted file mode 100644",
          "index 40945c006..000000000",
          `--- a/${file}`,
          "+++ /dev/null",
          "@@ -1 +0,0 @@",
          "-old",
        ].join("\n"),
      );

      const entries = readSnapshotEntries(dir);
      assert.equal(entries.length, 2);
      const deleted = entries.find((entry) => entry.rev === 3);
      assert.equal(deleted.file, file);
      assert.equal(deleted.deleted, true);
      assert.equal(deleted.base, "");
      assert.equal(entries.find((entry) => entry.rev === 2).deleted, false);

      const latest = latestSnapshotEntries(entries.filter((entry) => entry.phase === "r2"));
      assert.equal(latest.length, 1);
      assert.equal(latest[0].rev, 3);
      assert.equal(latest[0].deleted, true);
      assert.deepEqual(evaluateSnapshotFreshness(latest), []);
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  });

  it("flags a latest deletion snapshot when the file exists again", () => {
    const result = evaluateSnapshotFreshness([
      { name: "exists-rev3.diff", file: relFile, base: "", deleted: true },
    ]);
    assert.equal(result[0].stale, true);
    assert.match(result[0].reason, /deleted in snapshot but still exists/);
  });

  it("marks a snapshot stale when the worktree blob differs", () => {
    const fresh = evaluateSnapshotFreshness([
      {
        name: "x-rev2.diff",
        file: relFile,
        base: execFileSync("git", ["hash-object", "--", relFile], {
          encoding: "utf8",
          cwd: repoRoot,
        }).trim(),
      },
    ]);
    assert.equal(fresh[0].stale, false);

    const stale = evaluateSnapshotFreshness([
      { name: "x-rev2.diff", file: relFile, base: "deadbeefdeadbeefdeadbeefdeadbeefdeadbeef" },
    ]);
    assert.equal(stale[0].stale, true);
    assert.match(stale[0].reason, /snapshot deadbeefd vs worktree/);
  });

  it("flags a snapshot for a file that no longer exists", () => {
    const result = evaluateSnapshotFreshness([
      { name: "gone-rev2.diff", file: "adlo/does-not-exist.ts", base: "abc1234" },
    ]);
    assert.equal(result[0].stale, true);
    assert.match(result[0].reason, /no longer exists/);
  });

  it("skips new-file snapshots that carry no blob hash", () => {
    // `new file mode` 的 diff 没有 index 右侧可比；跳过而不是误判过期。
    assert.deepEqual(
      evaluateSnapshotFreshness([{ name: "n-rev2.diff", file: relFile, base: "" }]),
      [],
    );
  });

  it("compares only each file's latest rev per phase", () => {
    const entries = [
      { name: "a-r1-rev1.diff", file: "a.ts", base: "old", phase: "r1", rev: 1 },
      { name: "a-r1-rev3.diff", file: "a.ts", base: "new", phase: "r1", rev: 3 },
      { name: "a-r1-rev2.diff", file: "a.ts", base: "mid", phase: "r1", rev: 2 },
      { name: "a-r2-rev1.diff", file: "a.ts", base: "r2", phase: "r2", rev: 1 },
      { name: "b-r1-rev2.diff", file: "b.ts", base: "b2", phase: "r1", rev: 2 },
    ];
    const latest = latestSnapshotEntries(entries);
    assert.deepEqual(latest.map(({ name }) => name).sort(), [
      "a-r1-rev3.diff",
      "a-r2-rev1.diff",
      "b-r1-rev2.diff",
    ]);
  });

  it("parses manifest scopes and ignores the unowned bucket", () => {
    const scopes = scopesFromManifest(
      [
        "# Review manifest — r1 rev2",
        "",
        "## Scope ownership",
        "",
        "### clipboard-viewer (8)",
        "- a.ts",
        "### clipboard-styles (3)",
        "- b.css",
        "### 未归属 (1)",
        "- c.ts",
        "",
        "## 下一节",
      ].join("\n"),
    );
    assert.deepEqual([...scopes].sort(), ["clipboard-styles", "clipboard-viewer"]);
  });

  it("filters reports to the latest manifest scopes and keeps legacy behaviour without one", () => {
    const dir = mkdtempSync(path.join(tmpdir(), "adl-gate-scopes-"));
    try {
      const manifest = (rev) =>
        [
          `# Review manifest — r1 rev${rev}`,
          "",
          "## Scope ownership",
          "",
          "### clipboard-viewer (2)",
          "- a.tsm",
        ].join("\n");
      writeFileSync(path.join(dir, "manifest-r1-rev1.md"), manifest(1));
      writeFileSync(path.join(dir, "manifest-r1-rev3.md"), manifest(3));

      const entries = [
        { name: "clipboard-viewer-r1-rev3-report.md", text: "" },
        { name: "plugin-panel-r1-rev6-report.md", text: "" },
        { name: "clipboard-viewer-r2-rev1-report.md", text: "" },
        { name: "plugin-panel-r2-rev2-report.md", text: "" },
      ];
      assert.deepEqual(
        filterEntriesByManifestScopes(entries, dir).map(({ name }) => name),
        [
          "clipboard-viewer-r1-rev3-report.md",
          "clipboard-viewer-r2-rev1-report.md",
          "plugin-panel-r2-rev2-report.md",
        ],
      );

      const legacyDir = mkdtempSync(path.join(tmpdir(), "adl-gate-legacy-"));
      try {
        assert.equal(filterEntriesByManifestScopes(entries, legacyDir).length, entries.length);
      } finally {
        rmSync(legacyDir, { recursive: true, force: true });
      }
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  });

  it("reads archived scopes and ignores a missing or malformed marker", () => {
    const dir = mkdtempSync(path.join(tmpdir(), "adl-gate-archive-"));
    try {
      assert.equal(readArchiveScopes(dir).size, 0);
      const round = path.join(dir, "review", "deepening");
      mkdirSync(round, { recursive: true });
      writeFileSync(path.join(round, "scope-manifest.json"), '{"scopes":["a","b"]}');
      assert.deepEqual([...readArchiveScopes(round)].sort(), ["a", "b"]);
      writeFileSync(path.join(round, "scopes.json"), '{"scopes":["a","b"]}');
      assert.deepEqual([...readArchiveScopes(round)].sort(), ["a", "b"]);
      writeFileSync(path.join(dir, "scopes.json"), '{"scopes":["legacy"]}');
      assert.deepEqual([...readArchiveScopes(dir)], ["legacy"]);
      writeFileSync(path.join(dir, "scopes.json"), "{ not json");
      assert.equal(readArchiveScopes(dir).size, 0);
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  });

  it("reads final deepening reports without abbreviating their phase and revision", () => {
    const dir = mkdtempSync(path.join(tmpdir(), "adl-gate-archive-round-"));
    try {
      writeFileSync(path.join(dir, "deepening-round-r1-rev3-report.md"), "## 范围\n");
      writeFileSync(path.join(dir, "deepening-round-r2-rev2-report.md"), "## 范围\n");
      writeFileSync(path.join(dir, "progress-2026-12-17-190412.md"), "not a report");
      const result = readReportEntries(dir, { deep: true });
      assert.deepEqual(
        result.map((entry) => entry.name),
        ["deepening-round-r1-rev3.md", "deepening-round-r2-rev2.md"],
      );
      // An unrelated R1 scope is rejected; an empty R2 scope does not hide unrelated R2 work.
      assert.deepEqual(
        filterEntriesByScopes(result, { r1: new Set(["unrelated-scope"]), r2: new Set() }).map(
          (entry) => entry.name,
        ),
        ["deepening-round-r2-rev2.md"],
      );
      assert.deepEqual(
        filterEntriesByScopes(result, { r1: new Set(["deepening-round"]), r2: new Set() }).map(
          (entry) => entry.name,
        ),
        ["deepening-round-r1-rev3.md", "deepening-round-r2-rev2.md"],
      );
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  });

  it("finds the latest progress file across both independent progress roots", () => {
    const dir = mkdtempSync(path.join(tmpdir(), "adl-progress-roots-"));
    try {
      const rcDir = path.join(dir, "docs", "root-cause-to-close", "2026-12");
      const deepeningDir = path.join(
        dir,
        "docs",
        "architecture",
        "deepening",
        "current",
        "2026-12",
      );
      mkdirSync(rcDir, { recursive: true });
      mkdirSync(deepeningDir, { recursive: true });
      const older = path.join(rcDir, "progress-2026-12-01-100000.md");
      const newer = path.join(deepeningDir, "progress-2026-12-18-100000.md");
      writeFileSync(older, "# old\n");
      writeFileSync(newer, "# new\n");
      utimesSync(older, new Date("2026-12-01T10:00:00Z"), new Date("2026-12-01T10:00:00Z"));
      utimesSync(newer, new Date("2026-12-18T10:00:00Z"), new Date("2026-12-18T10:00:00Z"));
      assert.equal(findLatestProgressFile(dir), newer);

      const newest = path.join(rcDir, "progress-2026-12-19-100000.md");
      writeFileSync(newest, "# newest\n");
      utimesSync(newest, new Date("2026-12-19T10:00:00Z"), new Date("2026-12-19T10:00:00Z"));
      assert.equal(findLatestProgressFile(dir), newest);
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  });
});
