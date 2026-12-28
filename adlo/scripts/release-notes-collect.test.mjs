import test from "node:test";
import assert from "node:assert/strict";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import {
  buildCollectReport,
  collectProgress,
  computeSinceDate,
  extractProgressStatuses,
  parseProgressRows,
  queryGithubList,
  splitCompletedBefore,
} from "./release-notes-collect.mjs";

test("computes the issue/PR query date one day before the tag date", () => {
  assert.equal(computeSinceDate("2026-12-21T01:13:01+08:00"), "2026-12-20");
  assert.equal(computeSinceDate("2026-01-01T00:00:00Z"), "2025-12-31");
  assert.throws(() => computeSinceDate("not-a-date"), /invalid ISO date/);
});

test("parses progress summary rows from a monthly README", () => {
  const rows = parseProgressRows(
    [
      "# 2026-12",
      "",
      "| 日期 | 进度文件 | 摘要 |",
      "| --- | --- | --- |",
      "| 2026-12-23 | [progress-2026-12-23-044815.md](./progress-2026-12-23-044815.md) | 终端迁移与右侧面板修复 |",
      "| 无效行 | [x](./x.md) | 忽略 |",
    ].join("\n"),
  );
  assert.deepEqual(rows, [
    {
      date: "2026-12-23",
      name: "progress-2026-12-23-044815.md",
      href: "./progress-2026-12-23-044815.md",
      summary: "终端迁移与右侧面板修复",
    },
  ]);
});

test("extracts unique top-level progress statuses in order and ignores nested fields", () => {
  const statuses = extractProgressStatuses(
    [
      "## [ ] 事项 1",
      "- 状态：已完成（用户确认） | 类型：需求",
      "  - 状态：`browserTabsSlice.ts` 根因说明，不应采集",
      "## [ ] 事项 2",
      "- 状态：待用户确认 | 类型：解决",
      "## [ ] 事项 3",
      "- 状态：已完成（用户确认） | 类型：修复",
      "- 状态：待用户确认 | 类型：补充",
    ].join("\n"),
  );
  assert.deepEqual(statuses, ["已完成（用户确认）", "待用户确认"]);
});

test("queries closed issues and merged PRs with the expected search window", () => {
  const calls = [];
  const run = (args) => {
    calls.push(args);
    return {
      ok: true,
      error: null,
      stdout: JSON.stringify([{ number: 7, title: "Example", url: "u" }]),
    };
  };

  const issues = queryGithubList("issues", { since: "2026-12-20", run });
  const prs = queryGithubList("prs", { since: "2026-12-20", run });

  assert.equal(issues.ok, true);
  assert.equal(issues.items.length, 1);
  assert.equal(prs.ok, true);
  assert.equal(calls[0].includes("closed:>=2026-12-20 -label:ci-failure"), true);
  assert.equal(calls[1].includes("merged:>=2026-12-20"), true);
  assert.equal(calls[1].includes("--base"), true);

  const failed = queryGithubList("issues", {
    since: "2026-12-20",
    run: () => ({ ok: false, error: "gh auth failed", stdout: "" }),
  });
  assert.deepEqual(failed, { ok: false, error: "gh auth failed", items: [] });

  const invalid = queryGithubList("prs", {
    since: "2026-12-20",
    run: () => ({ ok: true, error: null, stdout: "not json" }),
  });
  assert.equal(invalid.ok, false);
  assert.match(invalid.error, /invalid JSON/);
});

test("builds a report that records source gaps, statuses, and old-path existence", () => {
  const markdown = buildCollectReport({
    tag: "v0.1.8",
    tagDate: "2026-12-21T01:13:01+08:00",
    since: "2026-12-20",
    head: "abc1234",
    firstRelease: false,
    commits: ["abc1234 fix(core): example"],
    issues: { ok: true, error: null, items: [] },
    prs: { ok: false, error: "gh auth failed", items: [] },
    progress: [
      {
        root: "docs/root-cause-to-close",
        month: "2026-12",
        items: [
          {
            date: "2026-12-23",
            name: "progress-2026-12-23-044815.md",
            href: "./progress-2026-12-23-044815.md",
            summary: "差异视图修复",
            exists: true,
            statuses: ["已完成（用户确认）", "待用户确认"],
          },
          {
            date: "2026-12-21",
            name: "progress-missing.md",
            href: "./progress-missing.md",
            summary: "缺失文件",
            exists: false,
            statuses: [],
          },
        ],
      },
    ],
    changed: [
      {
        label: "frontend app",
        path: "adlo/frontend/src/app",
        files: [
          { path: "adlo/frontend/src/app/features/new.tsx", status: "new" },
          { path: "adlo/frontend/src/app/features/old.tsx", status: "changed" },
        ],
      },
    ],
  });

  assert.match(markdown, /Release notes 采集报告 — v0\.1\.8\.\.HEAD/);
  assert.match(markdown, /closed issues：0 条（已查询，空结果）/);
  assert.match(markdown, /merged PRs：查询失败 — gh auth failed/);
  assert.match(markdown, /状态：已完成（用户确认） \/ 待用户确认/);
  assert.match(markdown, /进度文件缺失/);
  assert.match(markdown, /frontend app \(adlo\/frontend\/src\/app, 2\)/);
  assert.match(markdown, /features\/new\.tsx \[new\]/);
  assert.match(markdown, /features\/old\.tsx \[changed\]/);
  assert.match(markdown, /不写进发布说明/);
});

test("collectProgress keeps only progress files changed in the tag..HEAD range", () => {
  const root = mkdtempSync(join(tmpdir(), "adl-notes-progress-"));
  try {
    const monthDir = join(root, "docs/root-cause-to-close/2026-12");
    mkdirSync(monthDir, { recursive: true });
    writeFileSync(
      join(monthDir, "README.md"),
      [
        "# 2026-12",
        "",
        "| 日期 | 进度文件 | 摘要 |",
        "| --- | --- | --- |",
        "| 2026-12-23 | [progress-old.md](./progress-old.md) | 上一版已发布 |",
        "| 2026-12-24 | [progress-new.md](./progress-new.md) | 本区间改动 |",
      ].join("\n"),
      "utf8",
    );
    writeFileSync(join(monthDir, "progress-old.md"), "- 状态：已完成\n", "utf8");
    writeFileSync(join(monthDir, "progress-new.md"), "- 状态：待用户确认\n", "utf8");

    const filtered = collectProgress(root, {
      minDate: "2026-12-01",
      minMonth: "2026-12",
      changedPaths: new Set(["docs/root-cause-to-close/2026-12/progress-new.md"]),
    });
    const names = filtered.flatMap((group) => group.items.map((item) => item.name));
    assert.deepEqual(names, ["progress-new.md"]);

    const all = collectProgress(root, {
      minDate: "2026-12-01",
      minMonth: "2026-12",
      changedPaths: null,
    });
    assert.equal(all.flatMap((group) => group.items).length, 2);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

test("splits GitHub items completed at or before the previous tag commit", () => {
  const tagDate = "2026-12-26T23:56:58Z";
  const result = splitCompletedBefore(
    {
      ok: true,
      error: null,
      items: [
        { number: 16, closedAt: "2026-12-26T23:09:00Z" },
        { number: 23, closedAt: "2026-12-27T01:00:00Z" },
        { number: 24, closedAt: tagDate },
        { number: 25 },
        { number: 26, mergedAt: "2026-12-26T23:50:00Z" },
      ],
    },
    tagDate,
  );
  assert.deepEqual(
    result.current.items.map((item) => item.number),
    [23, 25],
  );
  assert.deepEqual(
    result.prior.map((item) => item.number),
    [16, 24, 26],
  );
  const failed = { ok: false, error: "gh auth failed", items: [] };
  assert.equal(splitCompletedBefore(failed, tagDate).current, failed);
  const firstRelease = { ok: true, error: null, items: [{ number: 1 }] };
  assert.equal(splitCompletedBefore(firstRelease, null).current, firstRelease);
});

test("report lists items excluded as belonging to the previous release", () => {
  const markdown = buildCollectReport({
    tag: "v0.3.0",
    tagDate: "2026-12-26T23:56:58+08:00",
    since: "2026-12-25",
    head: "abc1234",
    firstRelease: false,
    commits: [],
    issues: { ok: true, error: null, items: [] },
    prs: { ok: true, error: null, items: [] },
    priorIssues: [{ number: 16, title: "old" }],
    priorPrs: [{ number: 7, title: "merged before tag" }],
    progress: [],
    changed: [],
  });
  assert.match(markdown, /closed issues 已排除：1 条.*#16/);
  assert.match(markdown, /merged PRs 已排除：1 条.*#7/);
});

test("builds a first-release report without a previous tag", () => {
  const markdown = buildCollectReport({
    tag: null,
    tagDate: "2026-11-01T00:00:00+08:00",
    since: "2026-10-31",
    head: "abc1234",
    firstRelease: true,
    commits: ["abc1234 initial"],
    issues: { ok: true, error: null, items: [] },
    prs: { ok: true, error: null, items: [] },
    progress: [],
    changed: [],
  });
  assert.match(markdown, /首个版本（无 tag）/);
  assert.match(markdown, /first release: yes/);
});
