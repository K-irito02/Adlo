import test from "node:test";
import assert from "node:assert/strict";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { tmpdir } from "node:os";
import { findViolations } from "./check-source-assertions.mjs";

function fixture(source) {
  const dir = mkdtempSync(join(tmpdir(), "source-assertions-"));
  const testFile = join(dir, "view.test.ts");
  const target = join(dir, "view.ts");
  writeFileSync(target, source, "utf8");
  return { dir, testFile };
}

test("flags toContain literals that only match import declarations", () => {
  const { dir, testFile } = fixture(
    [
      'import { buildCollapsedLinesExtension } from "./cmCollapsedLines";',
      "",
      "export const value = 1;",
    ].join("\n"),
  );
  try {
    const text = [
      'const viewSource = readFileSync(new URL("./view.ts", import.meta.url), "utf8");',
      'expect(viewSource).toContain("buildCollapsedLinesExtension");',
    ].join("\n");
    assert.equal(findViolations(testFile, text).length, 1);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("accepts call-site literals and negative assertions", () => {
  const { dir, testFile } = fixture(
    ["export function buildCollapsedLinesExtension() {", "  return 1;", "}"].join("\n"),
  );
  try {
    const text = [
      'const viewSource = readFileSync(new URL("./view.ts", import.meta.url), "utf8");',
      'expect(viewSource).toContain("buildCollapsedLinesExtension(");',
      'expect(viewSource).not.toContain("removedHelper");',
    ].join("\n");
    assert.deepEqual(findViolations(testFile, text), []);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("accepts lazy-import consumption literals (default: m.X)", () => {
  const { dir, testFile } = fixture(
    [
      "export const DiffViewer = () => null;",
      "export const load = () =>",
      '  import("./view").then((m) => ({ default: m.DiffViewer }));',
    ].join("\n"),
  );
  try {
    const text = [
      'const viewSource = readFileSync(new URL("./view.ts", import.meta.url), "utf8");',
      'expect(viewSource).toContain("default: m.DiffViewer");',
    ].join("\n");
    assert.deepEqual(findViolations(testFile, text), []);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});
