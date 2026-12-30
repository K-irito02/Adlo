import test from "node:test";
import assert from "node:assert/strict";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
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
  const root = mkdtempSync(join(tmpdir(), "check-rust-changed-fixture-"));
  try {
    mkdirSync(join(root, "crates", "pty", "src"), { recursive: true });
    writeFileSync(join(root, "crates", "pty", "Cargo.toml"), '[package]\nname = "adl-pty"\n');
    writeFileSync(join(root, "crates", "pty", "src", "lib.rs"), "");
    mkdirSync(join(root, "browser-engine", "src"), { recursive: true });
    writeFileSync(
      join(root, "browser-engine", "Cargo.toml"),
      '[package]\nname = "adlo-browser-engine"\n',
    );
    writeFileSync(join(root, "browser-engine", "src", "main.rs"), "");
    const options = { root };
    assert.deepEqual(testCommands(["adlo/crates/pty/src/lib.rs"], options), [
      ["test", "-p", "adl-pty", "--lib"],
    ]);
    assert.deepEqual(testCommands(["adlo/browser-engine/src/main.rs"], options), [
      ["test", "-p", "adlo-browser-engine", "--bins"],
    ]);
    assert.deepEqual(testCommands(["adlo/Cargo.lock"], options), [
      ["test", "--workspace", "--lib"],
      ["test", "-p", "adlo-browser-engine", "--bins"],
    ]);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});
