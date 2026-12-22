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

test("flags toMatch regexes with cross-line wildcards on source variables", () => {
  const { dir, testFile } = fixture(
    ["export function a() {", "  if (x) return;", "}", "export function b() {", "}"].join("\n"),
  );
  try {
    const text = [
      'const viewSource = readFileSync(new URL("./view.ts", import.meta.url), "utf8");',
      "expect(viewSource).toMatch(/if \\(x\\) \\{[\\s\\S]*?return;/);",
      "expect(viewSource).toMatch(/foo.*bar/s);",
      "expect(viewSource).not.toMatch(/gone[\\s\\S]*?here/);",
      "expect(viewSource).toMatch(/single line/);",
      "expect(viewSource).toMatch(/\\{[^}]*return;/);",
    ].join("\n");
    const violations = findViolations(testFile, text);
    assert.equal(violations.length, 2);
    assert.deepEqual(
      violations.map((item) => [item.line, item.kind]),
      [
        [2, "cross-line-regex"],
        [3, "cross-line-regex"],
      ],
    );
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("honours per-line source-assertion-allow for cross-line regexes", () => {
  const { dir, testFile } = fixture("export const x = 1;\n");
  try {
    const text = [
      'const viewSource = readFileSync(new URL("./view.ts", import.meta.url), "utf8");',
      "expect(viewSource).toMatch(/a[\\s\\S]*b/); // source-assertion-allow: bounded by fixture",
    ].join("\n");
    assert.deepEqual(findViolations(testFile, text), []);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});
