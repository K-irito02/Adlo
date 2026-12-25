import test from "node:test";
import assert from "node:assert/strict";
import {
  assertMainWorktree,
  inspectMainWorktree,
  mainWorktreeGuardMessage,
} from "./release/main-worktree.mjs";

const porcelainMain = "worktree E:/wt/SourceWorkspace\nHEAD 1234567\nbranch refs/heads/main\n";
const porcelainSlot = [
  "worktree E:/wt/SourceWorkspace",
  "HEAD 1234567",
  "branch refs/heads/main",
  "",
  "worktree E:/wt/SourceWorkspace-worktrees/slot-1",
  "HEAD 89abcde",
  "branch refs/heads/slot-1",
  "",
].join("\n");

function fakeGit({ branch, toplevel, porcelain }) {
  return (args) => {
    if (args[0] === "branch") return { status: 0, stdout: `${branch}\n` };
    if (args[0] === "rev-parse") return { status: 0, stdout: `${toplevel}\n` };
    if (args[0] === "worktree") return { status: 0, stdout: porcelain };
    return { status: 1, stdout: "" };
  };
}

test("inspectMainWorktree accepts only the main worktree on branch main", () => {
  const ok = inspectMainWorktree(
    "E:/wt/SourceWorkspace",
    fakeGit({
      branch: "main",
      toplevel: "E:/wt/SourceWorkspace",
      porcelain: porcelainMain,
    }),
  );
  assert.equal(ok.ok, true);
  assert.equal(ok.isMainPath, true);

  const slotBranch = inspectMainWorktree(
    "E:/wt/SourceWorkspace-worktrees/slot-1",
    fakeGit({
      branch: "slot-1",
      toplevel: "E:/wt/SourceWorkspace-worktrees/slot-1",
      porcelain: porcelainSlot,
    }),
  );
  assert.equal(slotBranch.ok, false);
  assert.equal(slotBranch.isMainPath, false);
  assert.match(
    mainWorktreeGuardMessage(slotBranch, "release:build:local"),
    /must run in the main worktree on branch "main".*slot-1.*SourceWorkspace/s,
  );

  const otherWorktreeOnMainName = inspectMainWorktree(
    "E:/wt/elsewhere",
    fakeGit({
      branch: "main",
      toplevel: "E:/wt/elsewhere",
      porcelain: porcelainMain,
    }),
  );
  assert.equal(otherWorktreeOnMainName.ok, false);
  assert.equal(otherWorktreeOnMainName.isMainPath, false);
});

test("assertMainWorktree throws with the switch target for non-main worktrees", () => {
  assert.throws(
    () =>
      assertMainWorktree(
        "E:/wt/SourceWorkspace-worktrees/slot-1",
        "release:build",
        fakeGit({
          branch: "slot-1",
          toplevel: "E:/wt/SourceWorkspace-worktrees/slot-1",
          porcelain: porcelainSlot,
        }),
      ),
    /switch to E:\/wt\/SourceWorkspace and rerun there/,
  );
  assert.doesNotThrow(() =>
    assertMainWorktree(
      "E:/wt/SourceWorkspace",
      "release:build",
      fakeGit({
        branch: "main",
        toplevel: "E:/wt/SourceWorkspace",
        porcelain: porcelainMain,
      }),
    ),
  );
});
