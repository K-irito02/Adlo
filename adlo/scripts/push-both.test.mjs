import test from "node:test";
import assert from "node:assert/strict";
import {
  assertAligned,
  classifyRemoteState,
  formatBacklogWarning,
  inspectRemotes,
  parseTargets,
  shouldWatchCi,
  summarizePushOutput,
  summarizeRemoteChecks,
} from "./push-both.mjs";

test("parseTargets ignores the pnpm argument separator and control flags", () => {
  assert.deepEqual(parseTargets(["--", "main", "slot-1", "slot-2"]), ["main", "slot-1", "slot-2"]);
  assert.deepEqual(parseTargets([]), []);
  assert.deepEqual(parseTargets(["main"]), ["main"]);
  assert.deepEqual(parseTargets(["--", "main", "--allow-diverged"]), ["main"]);
  assert.deepEqual(parseTargets(["--", "main", "--watch-ci"]), ["main"]);
  assert.deepEqual(parseTargets(["--", "main", "--no-watch-ci"]), ["main"]);
  assert.deepEqual(parseTargets(["--help"]), []);
  assert.deepEqual(parseTargets(["-h", "main"]), ["main"]);
});

test("shouldWatchCi defaults on for main pushes and supports explicit opt-out", () => {
  assert.equal(shouldWatchCi(["main", "slot-1", "slot-2"], ["main", "slot-1", "slot-2"]), true);
  assert.equal(shouldWatchCi(["slot-1"], ["slot-1"]), false);
  assert.equal(shouldWatchCi(["main", "--no-watch-ci"], ["main"]), false);
  assert.equal(shouldWatchCi(["slot-1", "--watch-ci"], ["slot-1"]), true);
});

test("formatBacklogWarning announces large unpushed ranges only", () => {
  assert.equal(formatBacklogWarning(20, "main"), null);
  assert.equal(formatBacklogWarning(Number.NaN, "main"), null);
  const warning = formatBacklogWarning(54, "main");
  assert.match(warning, /54 unpushed commits on main since origin\/main/);
  assert.match(warning, /push after each merge/);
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

test("summarizePushOutput keeps the tail and counts the whole gate log", () => {
  const text = ["line-1", "line-2", "line-3", "line-4", ""].join("\n");
  assert.deepEqual(summarizePushOutput(text, { tailLines: 2 }), {
    totalLines: 4,
    tail: ["line-3", "line-4"],
  });

  // CRLF（Windows 上 git hook 的输出）不能留下 \r，也不能算成额外空行。
  assert.deepEqual(summarizePushOutput("a\r\nb\r\n\r\n", { tailLines: 5 }), {
    totalLines: 2,
    tail: ["a", "b"],
  });

  // 输出行数少于尾部预算时原样返回，退出码与失败信息都留在尾部。
  assert.deepEqual(summarizePushOutput("gate failed\n", { tailLines: 25 }), {
    totalLines: 1,
    tail: ["gate failed"],
  });
  assert.deepEqual(summarizePushOutput("", { tailLines: 25 }), { totalLines: 0, tail: [] });
});

/**
 * 接线级用例：`inspectRemotes` 把 `merge-base --is-ancestor` 的实参顺序传反时，
 * 「本地领先」会被判成「落后」，push 会在有提交要推时直接拒绝（2026-12-13 首次实现
 * 即如此，纯函数用例覆盖不到这一层）。这里用假的 git runner 固定两种接线。
 */
test("inspectRemotes reads ancestry in the right direction", () => {
  const local = "a".repeat(40);
  const remote = "b".repeat(40);
  const fakeGit = (ancestorPairs) => (args) => {
    if (args[0] === "ls-remote") return { status: 0, stdout: `${remote}\trefs/heads/main\n` };
    if (args[0] === "merge-base") {
      // merge-base --is-ancestor <ancestor> <descendant>：祖先关系成立才返回 0。
      const [, , ancestor, descendant] = args;
      return { status: ancestorPairs.has(`${ancestor}->${descendant}`) ? 0 : 1, stdout: "" };
    }
    return { status: 1, stdout: "" };
  };
  const inspect = (ancestorPairs) =>
    inspectRemotes({
      repoRoot: ".",
      targets: ["main"],
      shas: new Map([["main", local]]),
      run: fakeGit(ancestorPairs),
    });

  // 本地领先一个提交：远程是本地祖先 → 可以推。
  const ahead = inspect(new Set([`${remote}->${local}`]));
  assert.deepEqual(
    ahead.checks.map((check) => check.state),
    ["ahead", "ahead"],
  );
  assert.equal(summarizeRemoteChecks(ahead.checks).behind.length, 0);

  // 本地落后一个提交：本地是远程祖先 → 必须先生成 merge 提示。
  const behind = inspect(new Set([`${local}->${remote}`]));
  assert.deepEqual(
    behind.checks.map((check) => check.state),
    ["behind", "behind"],
  );
  assert.equal(summarizeRemoteChecks(behind.checks).behind.length, 2);
});
