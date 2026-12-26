import test from "node:test";
import { spawnSync } from "node:child_process";
import assert from "node:assert/strict";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import {
  createFindingsSkeleton,
  createReport,
  mergeFindingsReports,
  resolveReportPath,
  validateReport,
  validateReportFile,
} from "./review-report.mjs";

const validReport = (count = 0) =>
  `## 范围\n\n- test\n\n## 上轮问题关闭情况\n\n- 无\n\n## 新增发现\n\n- 无\n\n## 结论\n\n- 需修复项：${count}\n`;

test("creates a skeleton with an explicit unfilled marker, not zero", () => {
  const dir = mkdtempSync(join(tmpdir(), "adl-review-report-"));
  try {
    const path = join(dir, "nested", "scope-r1-rev1-report.md");
    const text = createReport(path, { scope: "scope", phase: "r1", rev: 1 });
    assert.match(text, /^## 范围$/m);
    assert.match(text, /^## 结论$/m);
    assert.match(text, /^- 需修复项：未填写/m);
    assert.equal(readFileSync(path, "utf8"), text);
    const result = validateReport(text);
    assert.equal(result.ok, false, "an untouched skeleton must not validate");
    assert.ok(result.errors.some((error) => error.includes("需修复项")));
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("accepts an exact non-zero conclusion", () => {
  assert.deepEqual(validateReport(validReport(2)), { ok: true, errors: [], count: 2 });
});

test("rejects malformed counts that merely start with zero", () => {
  for (const count of ["0.5", "0/1", "0abc", "00"]) {
    const result = validateReport(validReport(count));
    assert.equal(result.ok, false, `expected ${count} to fail`);
    assert.ok(result.errors.some((error) => error.includes("需修复项")));
  }
});

test("accepts a parenthetical explanation after the conclusion count", () => {
  assert.deepEqual(validateReport(validReport("0（critical 0 / high 0）")), {
    ok: true,
    errors: [],
    count: 0,
  });
  assert.deepEqual(validateReport(validReport("2（critical 1 / medium 1）")), {
    ok: true,
    errors: [],
    count: 2,
  });
});

test("ignores prose mentions of 需修复项 outside the conclusion line", () => {
  const text = validReport(0).replace(
    "## 结论\n",
    "## 结论\n\n- 上一轮结论「需修复项：0」，本轮继续复核。\n",
  );
  assert.deepEqual(validateReport(text), { ok: true, errors: [], count: 0 });
});

test("rejects multiple conclusion lines", () => {
  const text = validReport(0).replace("## 结论\n", "## 结论\n\n- 需修复项：1\n");
  const result = validateReport(text);
  assert.equal(result.ok, false);
  assert.ok(result.errors.some((error) => error.includes("multiple conclusion lines")));
});

test("names the offending conclusion line in the error", () => {
  const result = validateReport(validReport("0abc"));
  assert.equal(result.ok, false);
  assert.ok(
    result.errors.some((error) => error.includes("需修复项") && error.includes("0abc")),
    "error should quote the offending line so the fix is obvious",
  );
});

test("resolves report paths against the repo root, not the caller cwd", () => {
  const repoRoot = fileURLToPath(new URL("../..", import.meta.url));
  assert.equal(
    resolveReportPath(".review-diffs/scope-r1-rev1-report.md"),
    join(repoRoot, ".review-diffs", "scope-r1-rev1-report.md"),
  );
  // 绝对路径原样保留，供测试与临时目录使用。
  const absolute = join(tmpdir(), "already-absolute.md");
  assert.equal(resolveReportPath(absolute), absolute);
});

test("reports missing required sections", () => {
  const result = validateReport("## 结论\n\n- 需修复项：0\n");
  assert.equal(result.ok, false);
  assert.ok(result.errors.some((error) => error.includes("范围")));
  assert.ok(result.errors.some((error) => error.includes("新增发现")));
});

test("refuses to overwrite an existing report unless forced", () => {
  const dir = mkdtempSync(join(tmpdir(), "adl-review-report-"));
  try {
    const path = join(dir, "scope-r1-rev1-report.md");
    createReport(path, { scope: "scope", phase: "r1", rev: 1 });
    assert.throws(
      () => createReport(path, { scope: "scope", phase: "r1", rev: 1 }),
      /already exists/,
    );
    assert.match(
      createReport(path, { scope: "scope", phase: "r1", rev: 1, force: true }),
      /需修复项：未填写/,
    );
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("validates a report file and reports missing files", () => {
  const dir = mkdtempSync(join(tmpdir(), "adl-review-report-"));
  try {
    const path = join(dir, "scope-r1-rev1-report.md");
    createReport(path, { scope: "scope", phase: "r1", rev: 1 });
    assert.equal(validateReportFile(path).ok, false, "skeleton is still unfilled");
    writeFileSync(path, validReport(0));
    assert.deepEqual(validateReportFile(path), { ok: true, errors: [], count: 0 });
    assert.equal(validateReportFile(join(dir, "missing.md")).ok, false);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("create-findings skeletons use the required headings and stay invalid until filled", () => {
  const dir = mkdtempSync(join(tmpdir(), "adl-review-findings-"));
  try {
    const path = join(dir, "standards-r1-rev1-findings.md");
    const text = createFindingsSkeleton(path, { axis: "Standards", phase: "r1", rev: 1 });
    assert.match(text, /^# Standards 轴 findings/m);
    assert.match(text, /^## 上轮问题关闭情况/m);
    assert.match(text, /^## 新增发现$/m);
    assert.match(text, /^## 记录不修$/m);
    assert.match(text, /^- 需修复项：未填写/m);
    assert.throws(
      () => createFindingsSkeleton(path, { axis: "Standards", phase: "r1", rev: 1 }),
      /already exists/,
    );
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("merges two axis findings files into a report with per-axis sections", () => {
  const dir = mkdtempSync(join(tmpdir(), "adl-review-merge-"));
  try {
    const standards = join(dir, "standards-r1-rev1-findings.md");
    const spec = join(dir, "spec-r1-rev1-findings.md");
    const out = join(dir, "deepening-round-r1-rev1-report.md");
    writeFileSync(
      standards,
      [
        "# Standards 轴 findings（r1 rev1）",
        "",
        "## 范围",
        "",
        "- axis：Standards",
        "",
        "## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）",
        "",
        "- 无上一轮 finding。",
        "",
        "## 新增发现",
        "",
        "### F1 [severity: medium] [category: 正确性]",
        "- 轴：Standards",
        "- 位置：a.ts:1",
        "",
        "## 记录不修",
        "",
        "- optional：保持现状。",
        "",
        "## 结论",
        "",
        "- 需修复项：1",
        "- critical/high/medium/low：0/0/1/0",
        "",
      ].join("\n"),
    );
    writeFileSync(
      spec,
      [
        "# Spec 轴 findings（r1 rev1）",
        "",
        "## 范围",
        "",
        "- axis：Spec",
        "",
        "## 上轮问题关闭情况",
        "",
        "- 无。",
        "",
        "## 新增发现",
        "",
        "- 无。",
        "",
        "## 结论",
        "",
        "- 需修复项：0",
        "",
      ].join("\n"),
    );

    const merged = mergeFindingsReports({
      path: out,
      standardsPath: standards,
      specPath: spec,
      scope: "deepening-round",
      phase: "r1",
      rev: 1,
    });
    assert.equal(merged.count, 1);
    assert.equal(merged.standardsCount, 1);
    assert.equal(merged.specCount, 0);
    const text = readFileSync(out, "utf8");
    assert.match(text, /^### Standards$/m);
    assert.match(text, /^### Spec$/m);
    assert.match(text, /a\.ts:1/);
    assert.match(text, /^- 需修复项：1$/m);
    assert.equal(validateReport(text).ok, true);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("merge requires valid axis conclusions and accepts an explicit deduped --count", () => {
  const dir = mkdtempSync(join(tmpdir(), "adl-review-merge-count-"));
  try {
    const standards = join(dir, "standards-r1-rev2-findings.md");
    const spec = join(dir, "spec-r1-rev2-findings.md");
    const out = join(dir, "deepening-round-r1-rev2-report.md");
    const findings = (count) =>
      `## 上轮问题关闭情况\n\n- 无。\n\n## 新增发现\n\n- 无。\n\n## 结论\n\n- 需修复项：${count}\n`;
    writeFileSync(standards, findings(2));
    writeFileSync(spec, findings(1));
    const merged = mergeFindingsReports({
      path: out,
      standardsPath: standards,
      specPath: spec,
      scope: "deepening-round",
      phase: "r1",
      rev: 2,
      count: 2,
    });
    assert.equal(merged.count, 2);
    assert.match(readFileSync(out, "utf8"), /^- 需修复项：2$/m);

    writeFileSync(standards, "## 新增发现\n\n- 无。\n\n## 结论\n\n- 需修复项：0\n");
    assert.throws(
      () =>
        mergeFindingsReports({
          path: out,
          standardsPath: standards,
          specPath: spec,
          scope: "deepening-round",
          phase: "r1",
          rev: 2,
        }),
      /missing "## 上轮问题关闭情况"/,
    );
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("accepts the `--` that pnpm forwards before the command", () => {
  // 技能文档记录的命令是 `pnpm run review:report -- check <path>`，pnpm 会把 `--` 一起传进来。
  const dir = mkdtempSync(join(tmpdir(), "adl-review-report-"));
  try {
    const path = join(dir, "scope-r1-rev1-report.md");
    createReport(path, { scope: "scope", phase: "r1", rev: 1 });
    const script = fileURLToPath(new URL("./review-report.mjs", import.meta.url));

    // 未填写的骨架必须先失败，防止「建好骨架就算通过」。
    const unfilled = spawnSync(process.execPath, [script, "--", "check", path], {
      encoding: "utf8",
    });
    assert.notEqual(unfilled.status, 0);
    assert.match(unfilled.stderr, /需修复项/);

    writeFileSync(path, validReport(0));
    const result = spawnSync(process.execPath, [script, "--", "check", path], { encoding: "utf8" });
    assert.equal(result.status, 0, result.stderr);
    assert.match(result.stdout, /需修复项：0/);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});
