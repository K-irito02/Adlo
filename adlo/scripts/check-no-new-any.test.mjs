import { describe, it } from "node:test";
import assert from "node:assert/strict";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { collectViolations, scanDiffText, scanFileText } from "./check-no-new-any.mjs";

const diff = (...lines) =>
  ["diff --git a/x.test.ts b/x.test.ts", "--- a/x.test.ts", "+++ b/x.test.ts", ...lines].join("\n");

describe("check-no-new-any", () => {
  it("flags an added `as any` cast", () => {
    const violations = scanDiffText(diff("+const s = (get() as any).browserTabs;"));
    assert.equal(violations.length, 1);
    assert.equal(violations[0].file, "x.test.ts");
  });

  it("flags an added `as unknown as` cast", () => {
    const violations = scanDiffText(diff("+const s = state as unknown as StoreState;"));
    assert.equal(violations.length, 1);
  });

  it("ignores removed lines and context lines", () => {
    const violations = scanDiffText(diff("-const old = (get() as any).x;", " const keep = 1;"));
    assert.deepEqual(violations, []);
  });

  it("honours the per-line opt-out", () => {
    const violations = scanDiffText(diff("+const s = (get() as any).x; // no-new-any-allow"));
    assert.deepEqual(violations, []);
  });

  it("passes clean additions", () => {
    const violations = scanDiffText(
      diff("+const patch: Partial<StoreState> = { browserTabs: [] };"),
    );
    assert.deepEqual(violations, []);
  });

  it("scans untracked files with the same opt-out and comment rules", () => {
    const text = [
      "// 示例：避免 as any",
      "const ok: Partial<StoreState> = {};",
      "const allowed = x as unknown as StoreState; // no-new-any-allow",
      "const bad = y as any;",
    ].join("\n");
    const violations = scanFileText("new.test.ts", text);
    assert.equal(violations.length, 1);
    assert.match(violations[0].text, /const bad = y as any/);
  });

  it("collects violations from untracked new store test files in base mode", () => {
    const root = mkdtempSync(join(tmpdir(), "adl-no-new-any-"));
    const rel = "adlo/frontend/src/app/stores/__tests__/new.test.ts";
    const outside = "adlo/frontend/src/app/utils/new.test.ts";
    try {
      mkdirSync(join(root, dirname(rel)), { recursive: true });
      writeFileSync(join(root, rel), "const s = state as unknown as StoreState;\n", "utf8");
      const fakeGit = (args) => {
        if (args[0] === "diff" && args.includes("-U0")) {
          return "";
        }
        if (args[0] === "diff") {
          return "";
        }
        if (args[0] === "ls-files") {
          // changedFiles 以 -z 读取未跟踪文件（NUL 分隔，兼容非 ASCII 路径）。
          return `${rel}\0${outside}\0`;
        }
        return "";
      };
      const violations = collectViolations(fakeGit, "HEAD", root);
      assert.equal(violations.length, 1);
      assert.equal(violations[0].file, rel);
    } finally {
      rmSync(root, { recursive: true, force: true });
    }
  });
});
