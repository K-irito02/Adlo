import test from "node:test";
import assert from "node:assert/strict";
import { assertAligned, parseTargets } from "./push-both.mjs";

test("parseTargets ignores the pnpm argument separator and the divergence flag", () => {
  assert.deepEqual(parseTargets(["--", "main", "slot-1", "slot-2"]), ["main", "slot-1", "slot-2"]);
  assert.deepEqual(parseTargets([]), []);
  assert.deepEqual(parseTargets(["main"]), ["main"]);
  assert.deepEqual(parseTargets(["--", "main", "--allow-diverged"]), ["main"]);
});

test("assertAligned accepts one branch and identical tips", () => {
  assert.equal(assertAligned(new Map([["main", "a".repeat(40)]])), null);
  assert.equal(
    assertAligned(
      new Map([
        ["main", "a".repeat(40)],
        ["slot-1", "a".repeat(40)],
        ["slot-2", "a".repeat(40)],
      ]),
    ),
    null,
  );
});

test("assertAligned names the diverged tips", () => {
  const message = assertAligned(
    new Map([
      ["main", "b".repeat(40)],
      ["slot-1", "a".repeat(40)],
    ]),
  );
  assert.ok(message);
  assert.match(message, /branch tips differ/);
  assert.match(message, /main=bbbbbbbbb/);
  assert.match(message, /slot-1=aaaaaaaaa/);
});
