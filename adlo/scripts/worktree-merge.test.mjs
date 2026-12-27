import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { classifyMerge, defaultMergeMessage, parseArgs, summarizeTail } from "./worktree-merge.mjs";

test("parseArgs reads branches, --message-file and opt-out flags", () => {
  assert.deepEqual(parseArgs(["--", "main", "slot-1", "slot-2", "--message-file", "msg.txt"]), {
    branches: ["main", "slot-1", "slot-2"],
    messageFile: "msg.txt",
    skipCheckAll: false,
    noAlign: false,
    help: false,
  });
  assert.deepEqual(parseArgs(["main", "slot-1", "--skip-check-all", "--no-align"]), {
    branches: ["main", "slot-1"],
    messageFile: null,
    skipCheckAll: true,
    noAlign: true,
    help: false,
  });
  assert.equal(parseArgs(["--help"]).help, true);
});

test("classifyMerge distinguishes merged, ff and no-ff tips", () => {
  const mainSha = "a".repeat(40);
  const sourceSha = "b".repeat(40);
  const isAncestor = (a, b) =>
    (a === mainSha && b === sourceSha) || (a === sourceSha && b === sourceSha) || a === b;

  assert.equal(classifyMerge({ mainSha, sourceSha, isAncestor }), "ff");
  assert.equal(
    classifyMerge({
      mainSha,
      sourceSha,
      isAncestor: (a, b) => a === sourceSha && b === mainSha,
    }),
    "merged",
  );
  assert.equal(
    classifyMerge({
      mainSha,
      sourceSha,
      isAncestor: (a, b) => a === b,
    }),
    "no-ff",
  );
});

test("defaultMergeMessage follows the repo merge-commit style", () => {
  assert.equal(defaultMergeMessage("slot-2", "main"), "merge: slot-2 into main");
});

test("summarizeTail keeps the last lines and counts the full output", () => {
  const { totalLines, tail } = summarizeTail("line1\nline2\nline3\nline4\n", 2);
  assert.equal(totalLines, 4);
  assert.deepEqual(tail, ["line3", "line4"]);
});

test("worktree-merge syncs cross-worktree local copies before check:all", () => {
  const source = readFileSync(new URL("./worktree-merge.mjs", import.meta.url), "utf8");
  const checkAll = source.indexOf('runPnpmScript("check:all"');
  const skillsSync = source.indexOf('"skills:worktrees:sync"');
  const docsSync = source.indexOf('"local-worktrees:sync"');
  assert.ok(checkAll > 0, "check:all invocation must be identifiable");
  assert.ok(skillsSync > 0 && skillsSync < checkAll, "skills sync must precede check:all");
  assert.ok(docsSync > 0 && docsSync < checkAll, "local assets sync must precede check:all");
});
