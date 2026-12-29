import test from "node:test";
import assert from "node:assert/strict";
import { findDeadCodeAllows, isDeadCodeAllowScope } from "./check-rust-dead-code.mjs";

test("scopes to first-party Rust sources only", () => {
  assert.equal(isDeadCodeAllowScope("adlo/crates/browser/src/download_manager.rs"), true);
  assert.equal(isDeadCodeAllowScope("adlo/browser-engine/src/server.rs"), true);
  assert.equal(isDeadCodeAllowScope("adlo/crates/fxtranslate/src/lib.rs"), false);
  assert.equal(isDeadCodeAllowScope("adlo/crates/rust-pty/src/windows/child.rs"), false);
  assert.equal(isDeadCodeAllowScope("adlo/frontend/src/app.ts"), false);
  assert.equal(isDeadCodeAllowScope("docs/x.md"), false);
});

test("unconditional dead_code allows are flagged; cfg_attr and marked lines pass", () => {
  const currentLines = [
    "#![allow(dead_code)]",
    "#[allow(dead_code)]",
    "#[allow(dead_code)] // dead-code-allow: legacy wire shape",
    "// dead-code-allow: test seam",
    "#[allow(dead_code)]",
    "fn ok() {}",
    "#[allow(dead_code, unused_imports)]",
    "#[cfg_attr(not(windows), allow(dead_code))]",
    "#[expect(dead_code)]",
  ];
  const addedLines = currentLines.map((text, index) => ({ line: index + 1, text }));
  assert.deepEqual(findDeadCodeAllows({ file: "adlo/x.rs", addedLines, currentLines }), [
    { file: "adlo/x.rs", line: 1, text: "#![allow(dead_code)]" },
    { file: "adlo/x.rs", line: 2, text: "#[allow(dead_code)]" },
    { file: "adlo/x.rs", line: 7, text: "#[allow(dead_code, unused_imports)]" },
    { file: "adlo/x.rs", line: 9, text: "#[expect(dead_code)]" },
  ]);
});
