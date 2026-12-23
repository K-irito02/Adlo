import test from "node:test";
import assert from "node:assert/strict";
import { findUndocumentedPubs, hasDocAbove, isScopedRustSource } from "./check-rust-pub-docs.mjs";

test("scopes to crate/src and src-tauri/src Rust sources", () => {
  assert.equal(isScopedRustSource("adlo/crates/server/src/engine.rs"), true);
  assert.equal(isScopedRustSource("adlo/src-tauri/src/setup.rs"), true);
  assert.equal(isScopedRustSource("adlo/crates/server/tests/patch.rs"), false);
  assert.equal(isScopedRustSource("adlo/frontend/src/app.ts"), false);
});

test("requires a /// doc above new pub items, allowing attributes between", () => {
  const lines = [
    "/// Domain type consumed by the terminal engine.",
    "#[derive(Debug)]",
    "pub struct Documented;",
    "pub fn missing() {}",
    "/// Consumer: engine starts with this.",
    "pub async unsafe fn alsoDocumented() {}",
    "pub(crate) fn internalMissing() {}",
  ];
  assert.equal(hasDocAbove(lines, 2), true);
  assert.equal(hasDocAbove(lines, 3), false);
  assert.equal(hasDocAbove(lines, 5), true);
  assert.equal(hasDocAbove(lines, 6), false);
});

test("finds only added pub declarations that lack docs", () => {
  const currentLines = [
    "/// Consumer: engine uses it.",
    "pub struct Documented;",
    "pub fn missing() {}",
    "/// doc",
    '#[cfg(feature = "x")]',
    "pub(crate) const LIMIT: usize = 1;",
  ];
  const addedLines = currentLines.map((text, index) => ({ line: index + 1, text }));
  assert.deepEqual(
    findUndocumentedPubs({
      file: "adlo/crates/demo/src/lib.rs",
      addedLines,
      currentLines,
    }),
    [
      {
        file: "adlo/crates/demo/src/lib.rs",
        line: 3,
        name: "missing",
        visibility: "pub",
        text: "pub fn missing() {}",
      },
    ],
  );
});
