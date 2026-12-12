import assert from "node:assert/strict";
import { describe, it } from "node:test";
import {
  ALLOW_MARKER,
  checkTestSelectors,
  collectStringConstants,
  extractTestClassRefs,
  isAbsenceAssertion,
  isKnownClass,
  readCallArguments,
  resolveTemplateConstants,
  stringLiterals,
  templateLiterals,
} from "./check-test-selectors.mjs";

const patterns = (exact = [], prefixes = []) => ({ exact: new Set(exact), prefixes });

describe("extractTestClassRefs", () => {
  it("collects class tokens only from selector/class-name call arguments", () => {
    const text = [
      "const logDir = 'C:/repo/.adl-logs';",
      "const row = container.querySelector('.adl-tree__row .is-selected');",
      "expect(entry).toHaveClass('adl-tree__row is-current');",
      "expect(row.classList.contains('is-dragging')).toBe(true);",
    ].join("\n");
    assert.deepEqual(
      extractTestClassRefs(text).map((ref) => ref.name),
      ["adl-tree__row", "is-selected", "adl-tree__row", "is-current", "is-dragging"],
    );
    // 路径字符串里的 `.adl-logs` 不是选择器。
    assert.ok(!extractTestClassRefs(text).some((ref) => ref.name === "adl-logs"));
  });

  it("handles multi-line calls and reports the line of the literal", () => {
    const text = ["const el = document.querySelectorAll(", "  '.adl-plugin__item',", ");"].join(
      "\n",
    );
    assert.deepEqual(
      extractTestClassRefs(text).map((ref) => ({ name: ref.name, line: ref.line })),
      [{ name: "adl-plugin__item", line: 2 }],
    );
  });

  it("skips dynamic template tokens", () => {
    const text = "container.querySelector(`.adl-x--${variant}`);";
    assert.deepEqual(extractTestClassRefs(text), []);
  });
});

describe("readCallArguments / stringLiterals", () => {
  it("keeps attribute selectors with nested double quotes intact", () => {
    const text = `el.querySelector('.adl-label[title="目录A / A"]')`;
    const open = text.indexOf("(");
    const args = readCallArguments(text, open);
    assert.equal(args, `'.adl-label[title="目录A / A"]'`);
    assert.deepEqual(stringLiterals(args), [{ value: '.adl-label[title="目录A / A"]', start: 0 }]);
  });
});

describe("isAbsenceAssertion", () => {
  const at = (text) => text.indexOf(".adl-");

  it("detects assertions that the selector is gone", () => {
    for (const tail of [
      ".toBeNull()",
      ".toBeUndefined()",
      ".toHaveLength(0)",
      ".not.toBeInTheDocument()",
    ]) {
      const text = `expect(document.querySelector('.adl-legacy'))${tail};`;
      assert.equal(isAbsenceAssertion(text, at(text)), true, tail);
    }
    const arrays = "expect(document.querySelectorAll('.adl-legacy')).toHaveLength( 0 );";
    assert.equal(isAbsenceAssertion(arrays, arrays.indexOf(".adl-")), true);
  });

  it("keeps positive existence assertions under check", () => {
    const text = "expect(document.querySelector('.adl-legacy')).not.toBeNull();";
    assert.equal(isAbsenceAssertion(text, at(text)), false);
  });
});

describe("dynamic class patterns", () => {
  it("resolves local string constants in template literals", () => {
    const source = [
      "export function List({ baseClassName = 'adl-flat-list' }) {",
      "  const sentinel = `${baseClassName}-sentinel`;",
      "  return <div className={`adl-xlsx-preview--${theme}`} />;",
      "}",
    ].join("\n");
    const constants = collectStringConstants(source);
    assert.equal(constants.get("baseClassName"), "adl-flat-list");
    const resolved = templateLiterals(source).map((value) =>
      resolveTemplateConstants(value, constants),
    );
    assert.ok(resolved.includes("adl-flat-list-sentinel"));
    assert.ok(resolved.some((value) => value.startsWith("adl-xlsx-preview--${")));
  });

  it("matches literal classes and dynamic families only", () => {
    const known = patterns(["adl-tree__row"], ["adl-xlsx-preview--"]);
    assert.equal(isKnownClass("adl-tree__row", known), true);
    assert.equal(isKnownClass("adl-xlsx-preview--light", known), true);
    assert.equal(isKnownClass("adl-tree__ro", known), false);
    assert.equal(isKnownClass("is-current", known), false);
    // 前缀必须是写死的分隔符，不能把整个命名空间放行。
    assert.equal(isKnownClass("adl-anything", patterns([], [])), false);
  });
});

describe("checkTestSelectors", () => {
  const pattern = patterns(["adl-known"]);
  const read = (text) => () => text;

  it("reports selectors that never exist in source", () => {
    const text = "expect(container.querySelector('.is-always-visible')).not.toBeNull();";
    const problems = checkTestSelectors(["x.test.tsx"], pattern, read(text));
    assert.equal(problems.length, 1);
    assert.match(problems[0].message, /is-always-visible/);
    assert.equal(problems[0].line, 1);
  });

  it("accepts known classes and absence assertions", () => {
    const text = [
      "expect(container.querySelector('.adl-known')).not.toBeNull();",
      "expect(container.querySelector('.adl-legacy')).toBeNull();",
    ].join("\n");
    assert.deepEqual(checkTestSelectors(["x.test.tsx"], pattern, read(text)), []);
  });

  it("honors the per-line allow marker", () => {
    const text = `expect(wrapper.querySelector('.adl-computed')).not.toBeNull(); // ${ALLOW_MARKER}`;
    assert.deepEqual(checkTestSelectors(["x.test.tsx"], pattern, read(text)), []);
  });

  it("reports each class once per file and line", () => {
    const text = "a.querySelector('.adl-missing'); b.querySelector('.adl-missing');";
    assert.equal(checkTestSelectors(["x.test.tsx"], pattern, read(text)).length, 1);
  });
});
