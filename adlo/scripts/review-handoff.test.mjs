import test from "node:test";
import assert from "node:assert/strict";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { buildHandoffBlock } from "./review-handoff.mjs";

test("buildHandoffBlock summarizes latest reports and pending scopes", () => {
  const dir = mkdtempSync(join(tmpdir(), "adl-handoff-"));
  try {
    writeFileSync(join(dir, "alpha-r1-rev1-report.md"), "- 需修复项：2\n");
    writeFileSync(join(dir, "alpha-r1-rev2-report.md"), "- 需修复项：0\n");
    writeFileSync(join(dir, "beta-r1-rev1-report.md"), "- 需修复项：1\n");
    const block = buildHandoffBlock({ dir, phase: "r1", rev: 2 });
    assert.match(block, /alpha@rev2（需修复 0）/);
    assert.match(block, /beta@rev1（需修复 1）/);
    assert.match(block, /修复 beta 的未关闭项/);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});
