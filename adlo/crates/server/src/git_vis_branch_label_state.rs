//! 分支标签状态（颜色 slot + 拖拽顺序）的 SQLite 读写与工作区生命周期清理。
//!
//! 状态按 workspaceId 分桶；读取/写入路径会按 `workspaces` 表剪枝，工作区删除时
//! 由 `workspace_sidebar::remove_from_sidebar` 调用 `remove_workspace` 即时清理。

use std::collections::HashSet;

use adl_errors::AppError;
use adl_storage::{Database, EntityTable};
use adl_types::{GitVisBranchLabelState, WorkspaceMeta};

const GIT_VIS_BRANCH_LABEL_STATE_KEY: &str = "git_vis_branch_label_state";

fn read_state(db: &Database) -> Result<GitVisBranchLabelState, AppError> {
    let Some(raw) = db.get_state(GIT_VIS_BRANCH_LABEL_STATE_KEY)? else {
        return Ok(GitVisBranchLabelState::default());
    };
    match serde_json::from_str::<GitVisBranchLabelState>(&raw) {
        Ok(state) => Ok(state),
        Err(error) => {
            tracing::warn!(error = %error, "git_vis_branch_label_state: corrupt JSON, using empty state");
            Ok(GitVisBranchLabelState::default())
        },
    }
}

fn write_state(db: &Database, state: &GitVisBranchLabelState) -> Result<(), AppError> {
    let raw = serde_json::to_string(state).map_err(AppError::from)?;
    db.put_state(GIT_VIS_BRANCH_LABEL_STATE_KEY, &raw)
}

/// Reads the state and prunes buckets whose workspace no longer exists.
pub(crate) fn load(db: &Database) -> Result<GitVisBranchLabelState, AppError> {
    let mut state = read_state(db)?;
    if prune_inactive(db, &mut state)? {
        write_state(db, &state)?;
    }
    Ok(state)
}

/// Prunes inactive buckets before writing, so a stale writer cannot resurrect them.
pub(crate) fn save(db: &Database, state: &mut GitVisBranchLabelState) -> Result<(), AppError> {
    prune_inactive(db, state)?;
    write_state(db, state)
}

/// Removes one workspace's bucket immediately when the workspace is removed.
pub(crate) fn remove_workspace(db: &Database, workspace_id: &str) -> Result<bool, AppError> {
    let mut state = read_state(db)?;
    if state.workspaces.remove(workspace_id).is_none() {
        return Ok(false);
    }
    write_state(db, &state)?;
    Ok(true)
}

/// Keeps only workspace ids present in the `workspaces` table.
///
/// An empty table is treated as "not loaded yet" and skips pruning, matching the
/// store's construction-time safety rule: an empty reference set does not delete
/// everything.
fn prune_inactive(db: &Database, state: &mut GitVisBranchLabelState) -> Result<bool, AppError> {
    let workspaces: Vec<WorkspaceMeta> = db.list_entities(EntityTable::Workspaces)?;
    if workspaces.is_empty() {
        return Ok(false);
    }
    let active: HashSet<String> = workspaces.into_iter().map(|workspace| workspace.id).collect();
    let before = state.workspaces.len();
    state.workspaces.retain(|workspace_id, _| active.contains(workspace_id));
    Ok(state.workspaces.len() != before)
}
