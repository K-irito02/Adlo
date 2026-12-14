//! 分支标签状态（颜色 slot + 拖拽顺序）的 SQLite 读写与工作区生命周期清理。
//!
//! 状态按 workspaceId 分桶；JSON 读写、损坏回退与「按 `workspaces` 表剪枝」都在
//! `workspace_scoped_state` 里（所有按工作区持久化的状态共用一份）。本模块只声明
//! 类型与存储键。

use std::collections::HashMap;

use adl_errors::AppError;
use adl_storage::Database;
use adl_types::{GitVisBranchLabelState, GitVisBranchLabelWorkspaceState};

use crate::workspace_scoped_state::{self, WorkspaceScopedState};

const GIT_VIS_BRANCH_LABEL_STATE_KEY: &str = "git_vis_branch_label_state";

impl WorkspaceScopedState for GitVisBranchLabelState {
    type Bucket = GitVisBranchLabelWorkspaceState;

    fn workspaces_mut(&mut self) -> &mut HashMap<String, Self::Bucket> {
        &mut self.workspaces
    }
}

/// Reads the state and prunes buckets whose workspace no longer exists.
pub(crate) fn load(db: &Database) -> Result<GitVisBranchLabelState, AppError> {
    workspace_scoped_state::load(db, GIT_VIS_BRANCH_LABEL_STATE_KEY)
}

/// Prunes inactive buckets before writing, so a stale writer cannot resurrect them.
pub(crate) fn save(db: &Database, state: &mut GitVisBranchLabelState) -> Result<(), AppError> {
    workspace_scoped_state::save(db, GIT_VIS_BRANCH_LABEL_STATE_KEY, state)
}

/// Removes one workspace's bucket immediately when the workspace is removed.
pub(crate) fn remove_workspace(db: &Database, workspace_id: &str) -> Result<(), AppError> {
    workspace_scoped_state::remove_workspace::<GitVisBranchLabelState>(
        db,
        GIT_VIS_BRANCH_LABEL_STATE_KEY,
        workspace_id,
    )?;
    Ok(())
}
