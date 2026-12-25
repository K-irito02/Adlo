import { describe, it } from "node:test";
import assert from "node:assert/strict";
import {
  evaluatesOffOnNonWindowsNonTest,
  maskRust,
  scanRustSource,
} from "./check-rust-platform-cfg.mjs";

describe("check-rust-platform-cfg", () => {
  it("evaluates cfg predicates for non-Windows non-test builds", () => {
    assert.equal(evaluatesOffOnNonWindowsNonTest("windows"), true);
    assert.equal(evaluatesOffOnNonWindowsNonTest("test"), true);
    assert.equal(evaluatesOffOnNonWindowsNonTest("any(windows, test)"), true);
    assert.equal(evaluatesOffOnNonWindowsNonTest("not(windows)"), false);
    assert.equal(evaluatesOffOnNonWindowsNonTest('target_os = "windows"'), true);
  });

  it("masks comments, strings, chars and raw strings without losing line geometry", () => {
    const source = `let a = 'x';\n// helper() in comment\nlet s = "helper()";\nlet r = r#"helper()"#;\nlet b = helper();`;
    const masked = maskRust(source);
    assert.equal(masked.split("\n").length, 5);
    assert.equal(/\bhelper\b/.test(masked.split("\n")[1]), false);
    assert.equal(/\bhelper\b/.test(masked.split("\n")[2]), false);
    assert.equal(/\bhelper\b/.test(masked.split("\n")[3]), false);
    assert.equal(/\bhelper\b/.test(masked.split("\n")[4]), true);
  });

  it("flags a private helper called only from a cfg(windows) module", () => {
    const source = [
      "#[cfg(windows)]",
      "mod imp {",
      "    fn run() { helper(); }",
      "}",
      "",
      "fn helper() {}",
    ].join("\n");
    const violations = scanRustSource("adlo/src-tauri/src/sample.rs", source);
    assert.equal(violations.length, 1);
    assert.equal(violations[0].name, "helper");
    assert.equal(violations[0].line, 6);
  });

  it("flags a private helper called only from a nested cfg block inside a function", () => {
    const source = [
      "pub fn detect() {",
      "    #[cfg(windows)]",
      "    {",
      "        helper();",
      "    }",
      "    #[cfg(not(windows))]",
      "    {",
      "        fallback();",
      "    }",
      "}",
      "fn helper() {}",
      "#[cfg(not(windows))]",
      "fn fallback() {}",
    ].join("\n");
    const violations = scanRustSource("adlo/crates/adl-env/src/sample.rs", source);
    assert.deepEqual(
      violations.map((violation) => violation.name),
      ["helper"],
    );
  });

  it("keeps a cfg field's region scoped so it does not hide a later helper call", () => {
    const source = [
      "struct Options {",
      "    #[cfg(windows)]",
      "    windows_only: bool,",
      "}",
      "",
      "fn helper() {}",
      "fn caller() { helper(); }",
    ].join("\n");
    assert.deepEqual(scanRustSource("adlo/crates/adl-env/src/sample.rs", source), []);
  });

  it("flags a helper referenced only as a function value in cfg-gated code", () => {
    const source = [
      "#[cfg(windows)]",
      "mod imp {",
      "    fn run(xs: Vec<String>) { let _ = xs.into_iter().map(helper); }",
      "}",
      "fn helper(s: String) -> usize { s.len() }",
    ].join("\n");
    const violations = scanRustSource("adlo/src-tauri/src/sample.rs", source);
    assert.equal(violations.length, 1);
    assert.equal(violations[0].name, "helper");
  });

  it("flags a helper called only inside cfg(test)", () => {
    const source = [
      "#[cfg(test)]",
      "mod tests {",
      "    #[test]",
      "    fn t() { helper(); }",
      "}",
      "fn helper() {}",
    ].join("\n");
    const violations = scanRustSource("adlo/src-tauri/src/sample.rs", source);
    assert.equal(violations.length, 1);
    assert.equal(violations[0].name, "helper");
  });

  it("accepts a cfg-gated helper and helpers used by ungated code", () => {
    const source = [
      "#[cfg(windows)]",
      "mod imp {",
      "    fn run() { helper(); gated(); }",
      "}",
      "#[cfg(not(windows))]",
      "fn fallback() { gated(); }",
      "fn plain() { helper(); }",
      "#[cfg(any(windows, test))]",
      "fn gated() {}",
      "fn helper() {}",
    ].join("\n");
    assert.deepEqual(scanRustSource("adlo/src-tauri/src/sample.rs", source), []);
  });

  it("skips public functions", () => {
    const source = [
      "#[cfg(windows)]",
      "mod imp { fn run() { public_helper(); } }",
      "pub fn public_helper() {}",
    ].join("\n");
    assert.deepEqual(scanRustSource("adlo/src-tauri/src/sample.rs", source), []);
  });
});
