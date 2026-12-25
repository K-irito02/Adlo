/**
 * 本地测试包与正式发布都在 `main` 工作树分支执行。
 *
 * 发版构建会改写三处版本号、归档并按提交 SHA 打 tag；在 slot 工作树分支跑会让
 * 版本号/产物与 main 分叉。这里提供共享守卫：只在 main 分支且主工作树（不是
 * `-worktrees/<slot>`）放行，否则给出切换路径并拒绝。
 */
import { spawnSync } from "node:child_process";
import path from "node:path";

function defaultGit(args, cwd) {
  return spawnSync("git", args, { cwd, encoding: "utf8" });
}

function gitText(run, repoRoot, args) {
  const result = run(args, repoRoot);
  if (!result || result.status !== 0) return "";
  return (result.stdout ?? "").trim();
}

export function inspectMainWorktree(repoRoot, run = defaultGit) {
  const branch = gitText(run, repoRoot, ["branch", "--show-current"]);
  const toplevel = gitText(run, repoRoot, ["rev-parse", "--show-toplevel"]);
  const porcelain = gitText(run, repoRoot, ["worktree", "list", "--porcelain"]);
  const mainWorktree =
    porcelain
      .split(/\r?\n/)
      .find((line) => line.startsWith("worktree "))
      ?.slice("worktree ".length)
      .trim() || null;
  const samePath =
    Boolean(toplevel) &&
    Boolean(mainWorktree) &&
    path.resolve(toplevel).toLowerCase() === path.resolve(mainWorktree).toLowerCase();
  return {
    ok: branch === "main" && samePath,
    branch: branch || null,
    toplevel: toplevel || null,
    mainWorktree,
    isMainPath: samePath,
  };
}

/** 守卫拒绝文案：给出当前工作树与应切换到的 main 工作树路径。 */
export function mainWorktreeGuardMessage(state, command = "release") {
  if (state.ok) return null;
  const current = state.toplevel ?? "(unknown worktree)";
  const branch = state.branch ?? "(detached)";
  const target = state.mainWorktree ?? "the main worktree";
  return (
    `[release] ${command} must run in the main worktree on branch "main" ` +
    `(current: branch "${branch}" at ${current}); switch to ${target} and rerun there ` +
    "(slot worktrees only carry feature work and never bump versions or build release packages)"
  );
}

export function assertMainWorktree(repoRoot, command = "release", run = defaultGit) {
  const state = inspectMainWorktree(repoRoot, run);
  if (!state.ok) {
    throw new Error(mainWorktreeGuardMessage(state, command));
  }
  return state;
}
