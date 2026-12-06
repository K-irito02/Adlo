import assert from "node:assert/strict";
import test from "node:test";
import { isVendoredCratePath, vendoredCrates } from "./vendored-crates.mjs";

test("matches the vendored crate directory itself and any file under it", () => {
  assert.equal(isVendoredCratePath("adlo/crates/fxtranslate"), true);
  assert.equal(isVendoredCratePath("adlo/crates/fxtranslate/build.rs"), true);
  assert.equal(isVendoredCratePath("adlo/crates/fxtranslate/src/deep/nested.rs"), true);
  assert.equal(isVendoredCratePath("adlo/crates/fxtranslate/VENDORED.md"), true);
});

test("accepts Windows-style separators", () => {
  assert.equal(isVendoredCratePath("adlo\\crates\\fxtranslate\\src\\engine.rs"), true);
});

test("does not match first-party crates or same-prefix siblings", () => {
  assert.equal(isVendoredCratePath("adlo/crates/translate/src/lib.rs"), false);
  assert.equal(isVendoredCratePath("adlo/crates/plugin/src/content.rs"), false);
  // 同前缀兄弟目录必须不被误判（边界用 `/` 比较，而不是 startsWith 裸串）。
  assert.equal(isVendoredCratePath("adlo/crates/fxtranslate-fork/src/lib.rs"), false);
  assert.equal(isVendoredCratePath("adlo/crates/fxtranslate2/src/lib.rs"), false);
});

test("registered list is non-empty and normalized", () => {
  const crates = vendoredCrates();
  assert.ok(crates.length > 0);
  for (const crate of crates) {
    assert.equal(crate.includes("\\"), false, `${crate} 应使用正斜杠`);
    assert.equal(crate.startsWith("adlo/"), true, `${crate} 应是 adlo 下的相对路径`);
  }
});

test("returned list is a copy, not the internal array", () => {
  const first = vendoredCrates();
  first.push("adlo/crates/bogus");
  assert.equal(vendoredCrates().includes("adlo/crates/bogus"), false);
});
