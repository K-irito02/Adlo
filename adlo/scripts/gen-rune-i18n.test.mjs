import test from "node:test";
import assert from "node:assert/strict";
import { extractSource, renderCatalog, rustString } from "./gen-rune-i18n.mjs";

test("zh-CN and en-US dictionaries have identical key sets with shell labels", () => {
  const { zh, en } = extractSource();
  assert.deepEqual(Object.keys(zh).sort(), Object.keys(en).sort());
  assert.ok(Object.keys(zh).length >= 2000);
  assert.equal(zh.menuFile, "文件");
  assert.equal(en.menuFile, "File");
  assert.equal(zh.settingsLanguage, "语言");
  assert.equal(en.settingsLanguage, "Language");
  assert.equal(zh.toolFiles, "文件");
  assert.equal(en.toolFiles, "Files");
});

test("renderCatalog sorts keys and escapes Rust string literals", () => {
  const catalog = renderCatalog({ b: "乙", a: '甲"\\\n' }, { b: "B", a: 'A"\\\n' });
  assert.match(catalog, /pub static CATALOG: &\[\(&str, &str, &str\)\] = &\[/);
  assert.ok(catalog.indexOf('"a"') < catalog.indexOf('"b"'));
  assert.ok(catalog.includes('("a", "甲\\"\\\\\\n", "A\\"\\\\\\n"),'));
  assert.equal(rustString("\u0001"), '"\\u{1}"');
});

test("renderCatalog rejects key mismatch between locales", () => {
  assert.throws(() => renderCatalog({ a: "甲" }, { b: "乙" }), /i18n key mismatch/);
});

test("renderCatalog ignores inherited Object.prototype keys", () => {
  assert.throws(
    () => renderCatalog({ a: "甲", constructor: "构造" }, { a: "A" }),
    /missing in en-US=1/,
  );
  assert.throws(
    () => renderCatalog({ a: "甲" }, { a: "A", toString: "字符串" }),
    /extra in en-US=1/,
  );
});
