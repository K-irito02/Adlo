import test from "node:test";
import assert from "node:assert/strict";
import { assertAligned, classifyRemoteState, parseTargets } from "./push-both.mjs";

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

/**
 * 发版后的常态是 Gitee 领先一个 latest.json 提交。旧实现跑完全部门禁才被拒，
 * 因此这里锁定「落后」与「两端一致」两个分支，避免早退逻辑被删掉后回退。
 */
test("classifyRemoteState distinguishes behind, ahead, same, missing and diverged", () => {
  const local = "a".repeat(40);
  const remote = "b".repeat(40);
  assert.equal(
    classifyRemoteState({
      localSha: local,
      remoteSha: remote,
      remoteIsAncestor: false,
      localIsAncestor: true,
    }),
    "behind",
  );
  assert.equal(
    classifyRemoteState({
      localSha: local,
      remoteSha: remote,
      remoteIsAncestor: true,
      localIsAncestor: false,
    }),
    "ahead",
  );
  assert.equal(
    classifyRemoteState({
      localSha: local,
      remoteSha: local,
      remoteIsAncestor: false,
      localIsAncestor: false,
    }),
    "same",
  );
  assert.equal(
    classifyRemoteState({
      localSha: local,
      remoteSha: null,
      remoteIsAncestor: false,
      localIsAncestor: false,
    }),
    "missing",
  );
  assert.equal(
    classifyRemoteState({
      localSha: local,
      remoteSha: remote,
      remoteIsAncestor: false,
      localIsAncestor: false,
    }),
    "diverged",
  );
});
