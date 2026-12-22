import test from "node:test";
import assert from "node:assert/strict";
import { parseArgs } from "./review-red-proof.mjs";

test("parses the red-proof test, revert list and optional filters", () => {
  const options = parseArgs([
    "--test",
    "src/a.test.ts",
    "--revert",
    "adlo/frontend/src/a.ts",
    "--revert",
    "adlo/frontend/src/b.ts",
    "--base",
    "HEAD~1",
    "--name",
    "covers stale echo",
    "--timeout",
    "90000",
  ]);
  assert.equal(options.test, "src/a.test.ts");
  assert.deepEqual(options.reverts, ["adlo/frontend/src/a.ts", "adlo/frontend/src/b.ts"]);
  assert.equal(options.base, "HEAD~1");
  assert.equal(options.name, "covers stale echo");
  assert.equal(options.timeoutMs, 90_000);
  assert.deepEqual(parseArgs(["--help"]), {
    help: true,
    test: null,
    reverts: [],
    base: "HEAD",
    name: null,
    timeoutMs: 180_000,
  });
});

test("requires a test file and at least one reverted source file", () => {
  assert.throws(() => parseArgs(["--test", "src/a.test.ts"]), /at least one --revert/);
  assert.throws(() => parseArgs(["--revert", "adlo/frontend/src/a.ts"]), /--test is required/);
  assert.throws(
    () => parseArgs(["--test", "src/a.test.ts", "--revert", "x", "--timeout", "0"]),
    /--timeout/,
  );
});
