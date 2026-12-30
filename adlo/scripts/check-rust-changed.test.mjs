import test from "node:test";
import assert from "node:assert/strict";
import { isRustPath, testCommands } from "./check-rust-changed.mjs";

test("isRustPath recognizes workspace Rust sources and configs only", () => {
  for (const file of [
    "adlo/crates/pty/src/lib.rs",
    "adlo/rune-app/src/lib.rs",
    "adlo/browser-engine/src/main.rs",
    "adlo/Cargo.toml",
    "adlo/clippy.toml",
    "adlo/.cargo/config.toml",
  ]) {
    assert.equal(isRustPath(file), true, file);
  }
  for (const file of [
    "adlo/scripts/check-fast.mjs",
    "adlo/resources/env-baseline.json",
    "docs/architecture/x.md",
  ]) {
    assert.equal(isRustPath(file), false, file);
  }
});

test("testCommands scopes lib crates and bin-only crates", () => {
  assert.deepEqual(testCommands(["adlo/crates/pty/src/lib.rs"]), [
    ["test", "-p", "adl-pty", "--lib"],
  ]);
  assert.deepEqual(testCommands(["adlo/browser-engine/src/main.rs"]), [
    ["test", "-p", "adlo-browser-engine", "--bins"],
  ]);
  assert.deepEqual(testCommands(["adlo/Cargo.lock"]), [
    ["test", "--workspace", "--lib"],
    ["test", "-p", "adlo-browser-engine", "--bins"],
  ]);
});
