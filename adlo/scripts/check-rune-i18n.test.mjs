import test from "node:test";
import assert from "node:assert/strict";
import { findRuneI18nFindings, isRuneI18nScope } from "./check-rune-i18n.mjs";

test("scopes to Rune UI Rust sources only", () => {
  assert.equal(isRuneI18nScope("adlo/rune-app/src/lib.rs"), true);
  assert.equal(isRuneI18nScope("adlo/rune-app/src/browser.rs"), true);
  assert.equal(isRuneI18nScope("adlo/browser-engine/src/cef_runtime.rs"), false);
  assert.equal(isRuneI18nScope("adlo/resources/lib.rs"), false);
});

test("literal text calls pass while dynamic text calls are flagged", () => {
  const currentLines = [
    'let ok = text("设置");',
    "let bad = text(error);",
    'let formatted = text(format!("文件（{}）", count));',
    'let raw = raw_text(format!("{}{}", i18n::tr("路径："), path));',
  ];
  const addedLines = currentLines.map((text, index) => ({ line: index + 1, text }));
  assert.deepEqual(
    findRuneI18nFindings({
      file: "adlo/rune-app/src/lib.rs",
      addedLines,
      currentLines,
    }),
    [
      {
        file: "adlo/rune-app/src/lib.rs",
        line: 2,
        call: "let bad = text(error);",
      },
      {
        file: "adlo/rune-app/src/lib.rs",
        line: 3,
        call: 'let formatted = text(format!("文件（{}）", count));',
      },
    ],
  );
});

test("allow marker and definition/Method forms are ignored", () => {
  const currentLines = [
    "fn text(value: impl Into<String>) -> El {",
    'rune::text("raw");',
    "el.text(label);",
    'let ok = text(format!("文件（{}）", count)); // i18n-allow: count-only template',
    "// i18n-allow: static dep label",
    "let ok2 = text(label);",
    'let ok3 = text("安装");',
  ];
  const addedLines = currentLines.map((text, index) => ({ line: index + 1, text }));
  assert.deepEqual(
    findRuneI18nFindings({
      file: "adlo/rune-app/src/lib.rs",
      addedLines,
      currentLines,
    }),
    [],
  );
});

test("multi-line dynamic text call is flagged and marker on any span line clears it", () => {
  const currentLines = [
    "text(format!(",
    '  "帧 {}",',
    "  count",
    "));",
    "text(format!( // i18n-allow: count-only template",
    '  "帧 {}",',
    "  count",
    "));",
  ];
  const addedLines = currentLines.map((text, index) => ({ line: index + 1, text }));
  assert.deepEqual(
    findRuneI18nFindings({
      file: "adlo/rune-app/src/lib.rs",
      addedLines,
      currentLines,
    }),
    [
      {
        file: "adlo/rune-app/src/lib.rs",
        line: 1,
        call: "text(format!(",
      },
    ],
  );
});
