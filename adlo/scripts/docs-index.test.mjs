import assert from "node:assert/strict";
import { mkdtempSync, writeFileSync, readFileSync, rmSync, mkdirSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import {
  buildMonthIndex,
  collectIndexProblems,
  formatRunSummary,
  normalizeSummary,
  parseExistingIndex,
  readProgressSummary,
} from "./docs-index.mjs";

function monthDir() {
  const dir = mkdtempSync(join(tmpdir(), "adl-docs-index-"));
  return dir;
}

function writeProgress(dir, stamp, summary) {
  const body = [
    `# 进度 — ${stamp}`,
    "",
    ...(summary ? [`> 摘要：${summary}`] : []),
    "",
    "## [x] 事项",
    "",
  ];
  writeFileSync(join(dir, `progress-${stamp}.md`), body.join("\n"), "utf8");
}

test("formatRunSummary reports written and unchanged counts", () => {
  assert.equal(
    formatRunSummary({ written: 0, unchanged: 3 }),
    "[docs-index] 0 written, 3 unchanged",
  );
  assert.equal(
    formatRunSummary({ written: 2, unchanged: 1 }),
    "[docs-index] 2 written, 1 unchanged",
  );
});

test("normalizeSummary flattens newlines and escapes table pipes", () => {
  assert.equal(normalizeSummary("a|b\nc"), "a\\|b c");
});

test("readProgressSummary takes the first 摘要 line", () => {
  const dir = monthDir();
  try {
    writeProgress(dir, "2026-12-01-100000", "第一句");
    assert.equal(readProgressSummary(join(dir, "progress-2026-12-01-100000.md")), "第一句");
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("parseExistingIndex reads summaries and the preamble", () => {
  const text = [
    "# 2026-12 记录",
    "",
    "| 日期 | 进度文件 | 摘要 |",
    "| --- | --- | --- |",
    "| 2026-12-01 | [progress-2026-12-01-100000.md](./progress-2026-12-01-100000.md) | 旧摘要 |",
    "",
  ].join("\n");
  const { preamble, summaries } = parseExistingIndex(text);
  assert.deepEqual(preamble, ["# 2026-12 记录", ""]);
  assert.equal(summaries.get("progress-2026-12-01-100000.md"), "旧摘要");
});

test("buildMonthIndex sorts by filename and prefers the progress summary", () => {
  const dir = monthDir();
  try {
    writeProgress(dir, "2026-12-09-120000", "较早");
    writeProgress(dir, "2026-12-10-090000", "较晚");
    writeFileSync(
      join(dir, "README.md"),
      "# 2026-12 记录\n\n| 日期 | 进度文件 | 摘要 |\n| --- | --- | --- |\n",
      "utf8",
    );
    const { text, problems } = buildMonthIndex(dir);
    assert.deepEqual(problems, []);
    const rows = text.split("\n").filter((line) => line.startsWith("| 2026-"));
    assert.equal(rows.length, 2);
    assert.match(rows[0], /progress-2026-12-09-120000\.md\) \| 较早 \|$/);
    assert.match(rows[1], /progress-2026-12-10-090000\.md\) \| 较晚 \|$/);
    assert.ok(text.startsWith("# 2026-12 记录"));
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("buildMonthIndex keeps the hand-written summary when the file has no 摘要 line", () => {
  const dir = monthDir();
  try {
    writeProgress(dir, "2026-12-01-100000", null);
    writeFileSync(
      join(dir, "README.md"),
      [
        "# 2026-12 记录",
        "",
        "| 日期 | 进度文件 | 摘要 |",
        "| --- | --- | --- |",
        "| 2026-12-01 | [progress-2026-12-01-100000.md](./progress-2026-12-01-100000.md) | 历史摘要 |",
        "",
      ].join("\n"),
      "utf8",
    );
    const { text, problems } = buildMonthIndex(dir);
    assert.deepEqual(problems, []);
    assert.match(text, /\| 历史摘要 \|/);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("buildMonthIndex flags missing summaries and orphan rows", () => {
  const dir = monthDir();
  try {
    writeProgress(dir, "2026-12-02-100000", null);
    writeFileSync(
      join(dir, "README.md"),
      [
        "# 2026-12 记录",
        "",
        "| 日期 | 进度文件 | 摘要 |",
        "| --- | --- | --- |",
        "| 2026-12-01 | [progress-2026-12-01-999999.md](./progress-2026-12-01-999999.md) | 已删除 |",
        "",
      ].join("\n"),
      "utf8",
    );
    const { problems } = buildMonthIndex(dir);
    assert.equal(problems.length, 2);
    assert.ok(problems.some((problem) => problem.includes("缺少 `> 摘要：`")));
    assert.ok(problems.some((problem) => problem.includes("孤儿行")));
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("collectIndexProblems reports drift until the index is regenerated", () => {
  const dir = monthDir();
  try {
    writeProgress(dir, "2026-12-03-100000", "新条目");
    assert.notDeepEqual(collectIndexProblems(dir), []);
    const { text } = buildMonthIndex(dir);
    writeFileSync(join(dir, "README.md"), text, "utf8");
    assert.deepEqual(collectIndexProblems(dir), []);
    assert.match(readFileSync(join(dir, "README.md"), "utf8"), /新条目/);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

/**
 * 索引只收录 `progress-YYYY-MM-DD-HHmmss.md`；旧实现把不匹配的名字整个跳过，
 * 于是「文件在、索引没有、`--check` 照样通过」三者同时成立（2026-12-14 实测）。
 */
test("buildMonthIndex flags progress files the index would silently skip", () => {
  const dir = monthDir();
  try {
    writeProgress(dir, "2026-12-13-203500", "规范命名");
    writeFileSync(join(dir, "progress-2026-12-13-2035.md"), "> 摘要：漏掉的条目\n", "utf8");
    const { text, problems } = buildMonthIndex(dir);
    const rows = text.split("\n").filter((line) => line.startsWith("| 2026-"));
    assert.equal(rows.length, 1, "只有规范命名的文件进表");
    assert.equal(problems.length, 1);
    assert.match(problems[0], /progress-2026-12-13-2035\.md/);
    assert.match(problems[0], /HHmmss/);

    // 表与 README 一致时 --check 仍应因命名问题失败，而不是报 OK。
    writeFileSync(join(dir, "README.md"), text, "utf8");
    assert.ok(
      collectIndexProblems(dir).some((problem) => problem.includes("progress-2026-12-13-2035.md")),
      "check mode reports the misfiled name",
    );
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("buildMonthIndex preserves CRLF files", () => {
  const dir = monthDir();
  try {
    writeProgress(dir, "2026-12-04-100000", "条目");
    mkdirSync(dir, { recursive: true });
    writeFileSync(
      join(dir, "README.md"),
      "# 记录\r\n\r\n| 日期 | 进度文件 | 摘要 |\r\n| --- | --- | --- |\r\n",
      "utf8",
    );
    const { text } = buildMonthIndex(dir);
    assert.ok(text.includes("\r\n"));
    assert.ok(!/[^\r]\n/.test(text));
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("buildMonthIndex uses the supplied default title when creating a new month README", () => {
  const dir = monthDir();
  try {
    writeProgress(dir, "2026-12-05-100000", "加深项");
    const options = { defaultTitle: "# 2026-12 架构加深记录" };
    assert.notDeepEqual(collectIndexProblems(dir, options), []);
    const { text } = buildMonthIndex(dir, options);
    assert.ok(text.startsWith("# 2026-12 架构加深记录\n\n| 日期 | 进度文件 | 摘要 |"));
    writeFileSync(join(dir, "README.md"), text, "utf8");
    assert.deepEqual(collectIndexProblems(dir, options), []);
    // Existing preamble is preserved, so legacy README titles keep working.
    assert.equal(buildMonthIndex(dir, { defaultTitle: "# ignored" }).text, text);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});
