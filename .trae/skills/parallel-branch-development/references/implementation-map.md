# 并行分支开发：与既有实现映射

| 能力                                    | 位置                                                                                                                   |
| --------------------------------------- | ---------------------------------------------------------------------------------------------------------------------- |
| 工作树路径公式与增删                    | `adlo/crates/workspace/src/git/git_worktree.rs`（`sibling_worktree_dir`、`ensure_branch_worktree`、`remove_worktree`） |
| 特批换分支底层（建分支并切换）          | `adlo/crates/workspace/src/git/git_branch.rs`（`create_git_branch`、`switch_git_branch`、`adl-auto-stash`）            |
| 分支子卡片                              | `adlo/frontend/src/app/regions/right-panel/panels/BranchSubCard.tsx`、`stores/actions/gitBranchActions.ts`             |
| 设计边界（ignored 不跟随、不自动 push） | `docs/superpowers/specs/2026-10-15-git-worktree-design.md`                                                             |
| 磁盘治理                                | `adlo/.cargo/clean-target.ps1`、`adlo/AGENTS.md#磁盘空间管理`                                                          |
