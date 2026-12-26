import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

const script = fileURLToPath(new URL("./archive-review-reports.mjs", import.meta.url));

const validReport = () =>
  "## 范围\n\n- 无。\n\n## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）\n\n- 无上一轮 finding。\n\n## 新增发现\n\n- 无。\n\n## 记录不修\n\n- 无。\n\n## 结论\n\n- 需修复项：0\n- critical/high/medium/low：0/0/0/0\n";

test("archive --cleanup removes the whole snapshot directory after archiving", () => {
  const root = mkdtempSync(path.join(tmpdir(), "adl-archive-review-"));
  try {
    const reviewDir = path.join(root, "review-diffs");
    const progress = path.join(
      root,
      "docs",
      "architecture",
      "deepening",
      "2026-12",
      "progress-test.md",
    );
    mkdirSync(reviewDir, { recursive: true });
    mkdirSync(path.dirname(progress), { recursive: true });
    writeFileSync(progress, "# progress\n", "utf8");
    writeFileSync(path.join(reviewDir, "demo-r1-rev3-report.md"), validReport(), "utf8");
    writeFileSync(path.join(reviewDir, "demo-r2-rev2-report.md"), validReport(), "utf8");
    writeFileSync(path.join(reviewDir, "scopes.json"), '{"scopes":["demo"]}\n', "utf8");
    writeFileSync(path.join(reviewDir, "scopes.meta.json"), "{}\n", "utf8");

    const result = spawnSync(
      process.execPath,
      [script, "--dir", reviewDir, "--progress", progress, "--cleanup"],
      { encoding: "utf8" },
    );
    assert.equal(result.status, 0, result.stderr || result.stdout);
    assert.match(result.stdout, /directory removed/);
    assert.equal(existsSync(reviewDir), false, "snapshot dir must be fully removed");
    const archiveDir = path.join(path.dirname(progress), "reviews", "progress-test");
    assert.equal(existsSync(path.join(archiveDir, "demo-r1-rev3-report.md")), true);
    assert.equal(existsSync(path.join(archiveDir, "demo-r2-rev2-report.md")), true);
    assert.match(readFileSync(path.join(archiveDir, "scopes.json"), "utf8"), /"demo"/);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});
