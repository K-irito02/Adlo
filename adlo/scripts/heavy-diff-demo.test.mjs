import test from "node:test";
import assert from "node:assert/strict";
import { buildDemoLockfile } from "./heavy-diff-demo.mjs";

function fixture() {
  const lines = ["lockfileVersion: '9.0'", "", "importers:", "  .:", "    dependencies: {}"];
  lines.push("", "packages:", "");
  for (let index = 1; index <= 80; index += 1) {
    lines.push(`  package-${index}:`);
    lines.push(`    version: 1.0.${index}`);
  }
  return lines.join("\n");
}

test("buildDemoLockfile inserts, deletes and rewrites the demo diff", () => {
  const result = buildDemoLockfile(fixture());
  const lines = result.content.split("\n");
  assert.equal(lines[0], "lockfileVersion: '9.1-demo'");
  assert.equal(lines.filter((line) => line.includes("heavy-diff-demo inserted")).length, 40);
  assert.equal(lines.filter((line) => line.includes("12.29.9-demo")).length, 20);
  assert.equal(result.modified, 20);
});

test("buildDemoLockfile refuses to double-apply", () => {
  const once = buildDemoLockfile(fixture()).content;
  assert.throws(() => buildDemoLockfile(once), /demo marker/);
});
