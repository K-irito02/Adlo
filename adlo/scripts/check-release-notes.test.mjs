import test from "node:test";
import assert from "node:assert/strict";

import { NOTES_LIMITS, countChars, splitNotes, validateNotes } from "./release/notes.mjs";

const VALID = [
  "这个版本让终端里的 TUI 程序显示更干净，并修好了几处日常使用中的小问题。",
  "",
  "## ✨ 新功能",
  "- 剪贴板放大弹窗支持前后切换",
  "",
  "## English",
  "",
  "This release makes TUI apps render cleanly and fixes several everyday issues.",
  "",
  "### ✨ New",
  "- Back/forward navigation in the clipboard image viewer",
].join("\n");

test("accepts a bilingual note and reports per-language sizes", () => {
  const result = validateNotes(VALID);
  assert.equal(result.ok, true);
  assert.deepEqual(result.errors, []);
  assert.equal(result.chars.zh, countChars(result.zh));
  assert.equal(result.chars.en, countChars(result.en));
  assert.ok(result.chars.zh > 0 && result.chars.en > 0);
});

test("splits on the English marker and keeps both halves", () => {
  const { markerCount, zh, en } = splitNotes(VALID);
  assert.equal(markerCount, 1);
  assert.ok(zh.startsWith("这个版本"));
  assert.ok(en.startsWith("This release"));
  assert.equal(zh.includes("## English"), false);
  assert.equal(en.includes("## English"), false);
});

test("normalizes CRLF input instead of counting the extra bytes", () => {
  const crlf = VALID.replace(/\n/g, "\r\n");
  const result = validateNotes(crlf);
  assert.equal(result.ok, true);
  assert.equal(result.chars.zh, countChars(splitNotes(VALID).zh));
});

test("rejects a note with no English marker (the old single-language default)", () => {
  const result = validateNotes("Adlo v0.1.1 测试版本（非正式发布）\n\n仅用于验证更新链路");
  assert.equal(result.ok, false);
  assert.ok(result.errors.some((error) => error.includes("missing `## English`")));
});

test("rejects duplicate markers and empty halves", () => {
  const duplicate = `${VALID}\n## English\n\nsecond half`;
  assert.ok(
    validateNotes(duplicate).errors.some((error) => error.includes("expected one `## English`")),
  );

  const noZh = `## English\n\n${"only english".repeat(3)}`;
  const noZhResult = validateNotes(noZh);
  assert.equal(noZhResult.ok, false);
  assert.ok(noZhResult.errors.some((error) => error.includes("Chinese section")));

  const noEn = `只有中文，没有英文分界之后的内容。\n## English\n\n   `;
  const noEnResult = validateNotes(noEn);
  assert.equal(noEnResult.ok, false);
  assert.ok(noEnResult.errors.some((error) => error.includes("English section")));
});

test("rejects a language that exceeds the client limit", () => {
  const long = "字".repeat(NOTES_LIMITS.perLanguage + 1);
  const result = validateNotes(`${long}\n\n## English\n\n${long}`);
  assert.equal(result.ok, false);
  assert.ok(result.errors.some((error) => error.includes("Chinese section is")));
  assert.ok(result.errors.some((error) => error.includes("English section is")));
});

test("prerelease notes must spell out the test-build marker in both languages", () => {
  assert.equal(validateNotes(VALID, { prerelease: true }).ok, false);

  const testBuild = [
    "测试版本（非正式发布）：这个版本只用于验证更新链路。",
    "",
    "## English",
    "",
    "Test build (not a stable release): this build only verifies the update flow.",
  ].join("\n");
  assert.equal(validateNotes(testBuild, { prerelease: true }).ok, true);
});

test("counts code points, so one emoji is one character", () => {
  assert.equal(countChars("🐛"), 1);
  assert.equal(countChars("修复"), 2);
});
