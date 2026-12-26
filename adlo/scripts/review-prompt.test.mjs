import assert from "node:assert/strict";
import test from "node:test";
import { buildReviewPromptContext, parseCandidateRows, parseManifest } from "./review-prompt.mjs";

const MANIFEST = [
  "# Review manifest — r1 rev3",
  "",
  "- phase: `r1`",
  "- base: `3adb5a3948d19659810d12eec08e14d7978e5277`",
  "- base policy: 手动指定（--base）",
  "- commits: 12",
  "- files: 33",
  "",
  "## Scope ownership",
  "",
  "### deepening-round (23)",
  "- adlo/crates/browser/src/lib.rs",
  "- adlo/scripts/review-report.mjs",
  "",
  "## 文档（未写 diff，P5 同步）",
  "- docs/README.md",
].join("\n");

const PROGRESS = [
  "## 候选与落地",
  "",
  "| 编号 | 台账 ID | 标题 | 强度 | 依赖类型 | 状态 | 落地提交 |",
  "| --- | --- | --- | --- | --- | --- | --- |",
  "| C1 | B-22 | 浏览器事件按 tab 收口 | Strong | in-process | 已落地 | bec6e922e |",
  "| C2 | B-23 | 插件自动注入激活闸 | Strong | local-substitutable | 已落地 | aea219d4c |",
  "| 合计 | — | — | — | — | — | — |",
].join("\n");

test("parseManifest reads base/counts and scope ownership only", () => {
  const manifest = parseManifest(MANIFEST);
  assert.equal(manifest.phase, "r1");
  assert.equal(manifest.base, "3adb5a3948d19659810d12eec08e14d7978e5277");
  assert.equal(manifest.commits, 12);
  assert.equal(manifest.files, 33);
  assert.deepEqual(manifest.scopes, [
    {
      name: "deepening-round",
      count: 23,
      files: ["adlo/crates/browser/src/lib.rs", "adlo/scripts/review-report.mjs"],
    },
  ]);
});

test("parseCandidateRows extracts landed candidate table rows", () => {
  const rows = parseCandidateRows(PROGRESS);
  assert.deepEqual(rows, [
    {
      code: "C1",
      ledgerId: "B-22",
      title: "浏览器事件按 tab 收口",
      strength: "Strong",
      dependency: "in-process",
      status: "已落地",
      commit: "bec6e922e",
    },
    {
      code: "C2",
      ledgerId: "B-23",
      title: "插件自动注入激活闸",
      strength: "Strong",
      dependency: "local-substitutable",
      status: "已落地",
      commit: "aea219d4c",
    },
  ]);
});

test("buildReviewPromptContext includes fixed point, scope counts and candidate commits", () => {
  const manifest = parseManifest(MANIFEST);
  const text = buildReviewPromptContext({
    worktree: "E:/wt/slot-1",
    manifestPath: ".review-diffs/manifest-r1-rev3.md",
    phase: "r1",
    rev: 3,
    manifest,
    candidates: parseCandidateRows(PROGRESS),
    diffShortstat: "33 files changed, 2981 insertions(+), 749 deletions(-)",
    scopeFilter: null,
  });
  assert.match(text, /固定点 base：`3adb5a3948d19659810d12eec08e14d7978e5277`/);
  assert.match(text, /deepening-round \(23 files\)/);
  assert.match(text, /C1 \/ B-22 — 浏览器事件按 tab 收口 — 已落地 — 落地提交 `bec6e922e`/);
  assert.match(text, /commits=12 files=33；diff=33 files changed/);
  assert.doesNotMatch(text, /docs\/README\.md/);
});
