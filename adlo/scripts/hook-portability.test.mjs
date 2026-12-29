import test from "node:test";
import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

/**
 * Husky hooks run under whatever shell Git hands them (Git Bash / MSYS on
 * Windows, sh on macOS and Linux). Keep them on plain shell and free of
 * dependencies on the removed React/Tauri transition shells.
 */

const repoRoot = dirname(dirname(dirname(fileURLToPath(import.meta.url))));
const hooksDir = join(repoRoot, ".husky");

function hookFiles() {
  return readdirSync(hooksDir, { withFileTypes: true })
    .filter((entry) => entry.isFile() && !entry.name.startsWith("."))
    .map((entry) => entry.name)
    .sort();
}

test("husky hooks do not call xargs", () => {
  const offenders = [];
  for (const name of hookFiles()) {
    const lines = readFileSync(join(hooksDir, name), "utf8").split(/\r?\n/);
    lines.forEach((line, index) => {
      const code = line.trim();
      if (code.startsWith("#")) {
        return;
      }
      if (/(^|[\s|;(])xargs(\s|$)/.test(code)) {
        offenders.push(`${name}:${index + 1}`);
      }
    });
  }
  assert.deepEqual(
    offenders,
    [],
    "husky hooks must batch arguments with shell loops; xargs aborts on MSYS (bc_ctl.arg_max)",
  );
});

test("pre-commit and pre-push no longer depend on frontend or tauri shells", () => {
  for (const name of ["pre-commit", "pre-push"]) {
    const hook = readFileSync(join(hooksDir, name), "utf8");
    assert.doesNotMatch(hook, /adlo\/frontend|frontend\/|src-tauri|tauri\.conf/, name);
    assert.doesNotMatch(hook, /lint-staged|eslint|prettier/, name);
  }
});

test("pre-commit validates staged mjs files with node --check", () => {
  const hook = readFileSync(join(hooksDir, "pre-commit"), "utf8");
  assert.match(hook, /node --check "\$FILE"/);
  assert.match(hook, /check-script-lint\.mjs/);
});
