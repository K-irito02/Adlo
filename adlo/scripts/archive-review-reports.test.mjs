import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

const script = fileURLToPath(new URL("./archive-review-reports.mjs", import.meta.url));
const report =
  "## 范围\n\n- 无。\n\n## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）\n\n- 无上一轮 finding。\n\n## 新增发现\n\n- 无。\n\n## 记录不修\n\n- 无。\n\n## 结论\n\n- 需修复项：0\n- critical/high/medium/low：0/0/0/0\n";
const run = (...args) => spawnSync(process.execPath, [script, ...args], { encoding: "utf8" });

test("archive copies only the final selected reports and preserves the gate snapshot without --cleanup", () => {
  const root = mkdtempSync(path.join(tmpdir(), "adl-archive-review-"));
  try {
    const reviewDir = path.join(root, "review-diffs");
    const progressDir = path.join(root, "docs", "architecture", "deepening", "current", "2026-12");
    const progress = path.join(progressDir, "progress-2026-12-01-120000.md");
    mkdirSync(reviewDir, { recursive: true });
    mkdirSync(progressDir, { recursive: true });
    writeFileSync(progress, "# progress\n", "utf8");
    for (const name of [
      "demo-r1-rev2-report.md",
      "demo-r1-rev3-report.md",
      "demo-r2-rev2-report.md",
      "other-r1-rev4-report.md",
    ]) {
      writeFileSync(path.join(reviewDir, name), report, "utf8");
    }
    writeFileSync(path.join(reviewDir, "scopes.json"), '{"scopes":["demo"]}\n', "utf8");
    writeFileSync(path.join(reviewDir, "scopes.meta.json"), "{}\n", "utf8");
    const result = run("--dir", reviewDir, "--progress", progress);
    assert.equal(result.status, 0, result.stderr || result.stdout);
    const archived = path.join(progressDir, "reviews", "progress-2026-12-01-120000");
    assert.deepEqual(
      ["demo-r1-rev3-report.md", "demo-r2-rev2-report.md", "scopes.json"].filter((name) =>
        existsSync(path.join(archived, name)),
      ),
      ["demo-r1-rev3-report.md", "demo-r2-rev2-report.md", "scopes.json"],
    );
    assert.equal(existsSync(path.join(archived, "demo-r1-rev2-report.md")), false);
    assert.equal(existsSync(reviewDir), true);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

test("settlement archives final evidence before removing the snapshot", () => {
  const root = mkdtempSync(path.join(tmpdir(), "adl-archive-settle-"));
  try {
    const reviewDir = path.join(root, ".review-diffs");
    const progressDir = path.join(
      root,
      "docs",
      "architecture",
      "deepening",
      "current",
      "round-test",
    );
    const progress = path.join(progressDir, "progress-2026-12-01-120000.md");
    mkdirSync(reviewDir, { recursive: true });
    mkdirSync(path.join(progressDir, "reviews", path.basename(progress, ".md")), {
      recursive: true,
    });
    writeFileSync(progress, "# progress\n", "utf8");
    writeFileSync(path.join(progressDir, "notes.md"), "# scope notes\n", "utf8");
    for (const name of ["deepening-round-r1-rev3-report.md", "deepening-round-r2-rev2-report.md"]) {
      writeFileSync(path.join(reviewDir, name), report, "utf8");
      writeFileSync(
        path.join(
          progressDir,
          "reviews",
          path.basename(progress, ".md"),
          name.replace(/-report\.md$/, ".md"),
        ),
        "# reviewer input \u8bf4\u660e\n",
        "utf8",
      );
    }
    for (const name of ["progress-2026-12-01-120000.md", "notes.md"]) {
      writeFileSync(
        path.join(progressDir, "reviews", path.basename(progress, ".md"), name),
        report,
        "utf8",
      );
    }
    writeFileSync(path.join(reviewDir, "scopes.json"), '{"scopes":["deepening-round"]}\n', "utf8");
    const result = run("--repo", root, "--dir", reviewDir, "--progress", progress, "--cleanup");
    assert.equal(result.status, 0, result.stderr || result.stdout);
    const archive = path.join(
      root,
      "docs",
      "architecture",
      "reviews",
      "progress-2026-12-01-120000-deepening",
    );
    const reports = path.join(archive, "reviews", "progress-2026-12-01-120000");
    assert.match(result.stdout, /progress-2026-12-01-120000-deepening/);
    assert.equal(existsSync(path.join(reports, "deepening-round-r1-rev3-report.md")), false);
    assert.equal(readFileSync(path.join(reports, "deepening-round-r1-rev3.md"), "utf8"), report);
    assert.equal(readFileSync(path.join(reports, "deepening-round-r2-rev2.md"), "utf8"), report);
    assert.match(
      readFileSync(path.join(archive, "scope-manifest.json"), "utf8"),
      /deepening-round/,
    );
    assert.equal(existsSync(path.join(archive, "notes.md")), true);
    assert.equal(existsSync(path.join(archive, "progress-2026-12-01-120000.md")), true);
    assert.equal(existsSync(reviewDir), false);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

test("settlement refuses to overwrite an existing archive or use malformed scope metadata", () => {
  const root = mkdtempSync(path.join(tmpdir(), "adl-archive-conflict-"));
  try {
    const reviewDir = path.join(root, ".review-diffs");
    const progressDir = path.join(root, "docs", "architecture", "deepening", "current", "round");
    const progress = path.join(progressDir, "progress-2026-12-01-120000.md");
    const archive = path.join(
      root,
      "docs",
      "architecture",
      "reviews",
      "progress-2026-12-01-120000-deepening",
    );
    mkdirSync(reviewDir, { recursive: true });
    mkdirSync(progressDir, { recursive: true });
    writeFileSync(progress, "# progress\n", "utf8");
    for (const phase of ["r1", "r2"]) {
      writeFileSync(
        path.join(reviewDir, `deepening-round-${phase}-rev2-report.md`),
        report,
        "utf8",
      );
    }
    writeFileSync(path.join(reviewDir, "scopes.json"), '{"scopes":["deepening-round"]}\n', "utf8");
    mkdirSync(archive, { recursive: true });
    const existing = path.join(archive, "keep-this.txt");
    writeFileSync(existing, "existing archive", "utf8");
    const args = ["--repo", root, "--dir", reviewDir, "--progress", progress, "--cleanup"];
    assert.notEqual(run(...args).status, 0);
    assert.equal(readFileSync(existing, "utf8"), "existing archive");
    assert.equal(existsSync(reviewDir), true);
    rmSync(archive, { recursive: true, force: true });
    writeFileSync(path.join(progressDir, "scopes.json"), "{ malformed", "utf8");
    const malformed = run(...args);
    assert.notEqual(malformed.status, 0);
    assert.match(malformed.stderr, /invalid scopes\.json/);
    assert.equal(existsSync(archive), false);
    assert.equal(existsSync(reviewDir), true);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});
