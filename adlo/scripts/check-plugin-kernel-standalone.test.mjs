import { describe, it } from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

import { checkStatic } from "./check-plugin-kernel-standalone.mjs";

const here = path.dirname(fileURLToPath(import.meta.url));
const repoRoot = path.resolve(here, "..", "..");

const GOOD_PLUGIN = `
[package]
name = "adl-plugin"
version = "0.1.0"
edition = "2024"
license = "MIT"
description = "kernel"

# 注释里提到 .workspace = true 不应被当作违规。
[dependencies]
adl-errors = { version = "0.1.0", path = "../errors" }
semver = "1"
`;

const GOOD_ERRORS = `
[package]
name = "adl-errors"
version = "0.1.0"
edition = "2024"
license = "MIT"
description = "errors"

[dependencies]
thiserror = "2"
`;

/** 在临时目录里造一对 crate 清单，跑同一套静态规则。 */
function withManifests(plugin, errors, run) {
  // 临时 crate 必须落在 `adlo/crates/` 之下：静态规则按该目录判定 path 依赖归属。
  const temp = fs.mkdtempSync(path.join(repoRoot, "adlo", "crates", ".tmp-standalone-"));
  try {
    const pluginDir = path.join(temp, "plugin");
    const errorsDir = path.join(temp, "errors");
    fs.mkdirSync(pluginDir, { recursive: true });
    fs.mkdirSync(errorsDir, { recursive: true });
    fs.writeFileSync(path.join(pluginDir, "Cargo.toml"), plugin);
    fs.writeFileSync(path.join(errorsDir, "Cargo.toml"), errors);
    return run({ plugin: pluginDir, errors: errorsDir });
  } finally {
    fs.rmSync(temp, { recursive: true, force: true });
  }
}

describe("check-plugin-kernel-standalone static rules", () => {
  it("accepts explicit versions and ignores mentions of workspace inheritance in comments", () => {
    withManifests(GOOD_PLUGIN, GOOD_ERRORS, (dirs) => {
      assert.deepEqual(checkStatic(dirs), []);
    });
  });

  it("flags real workspace inheritance", () => {
    const plugin = GOOD_PLUGIN.replace('version = "0.1.0"', "version.workspace = true");
    withManifests(plugin, GOOD_ERRORS, (dirs) => {
      const problems = checkStatic(dirs);
      assert.ok(
        problems.some((problem) => problem.includes("workspace")),
        problems.join("\n"),
      );
    });
  });

  it("flags missing license/description metadata", () => {
    const plugin = GOOD_PLUGIN.replace('license = "MIT"', "").replace('description = "kernel"', "");
    withManifests(plugin, GOOD_ERRORS, (dirs) => {
      const problems = checkStatic(dirs);
      assert.ok(
        problems.some((problem) => problem.includes("license")),
        problems.join("\n"),
      );
    });
  });

  it("flags a path dependency that escapes adlo/crates", () => {
    const plugin = GOOD_PLUGIN.replace('path = "../errors"', 'path = "../../../src-tauri"');
    withManifests(plugin, GOOD_ERRORS, (dirs) => {
      const problems = checkStatic(dirs);
      assert.ok(
        problems.some((problem) => problem.includes("adlo/crates")),
        problems.join("\n"),
      );
    });
  });

  it("flags a dependency without an explicit version", () => {
    const plugin = GOOD_PLUGIN + 'serde = { features = ["derive"] }\n';
    withManifests(plugin, GOOD_ERRORS, (dirs) => {
      const problems = checkStatic(dirs);
      assert.ok(
        problems.some((problem) => problem.includes("serde")),
        problems.join("\n"),
      );
    });
  });

  it("passes against the manifests actually committed in the repo", () => {
    const plugin = fs.readFileSync(path.join(repoRoot, "adlo/crates/plugin/Cargo.toml"), "utf8");
    const errors = fs.readFileSync(path.join(repoRoot, "adlo/crates/errors/Cargo.toml"), "utf8");
    withManifests(plugin, errors, (dirs) => {
      assert.deepEqual(checkStatic(dirs), []);
    });
  });
});
