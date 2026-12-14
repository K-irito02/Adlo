//! 按 workspaceId 分桶状态的通用读写与剪枝。
//!
//! 所有形如 `{ workspaces: { workspaceId: bucket } }` 的持久状态（分支标签颜色/顺序
//! 等）共用这一份 JSON 读写、损坏回退与生命周期剪枝。字段专属的语义只剩「类型」
//! 与「键」；调用方不再各写一份 `read_state` / `write_state` / `prune_inactive`。
//!
//! 剪枝规则（与 `.agents/rules/workspace-scoped-state.md` 对齐）：
//! - 读取与写入路径都按当前 `workspaces` 表 id 集合剪枝，写入前先剪枝；
//! - `workspaces` 表为空时跳过剪枝（构造期 / 未加载不代表全删）；
//! - 工作区删除时由 `remove_workspace` 即时清理该桶。

use std::collections::{HashMap, HashSet};

use adl_errors::AppError;
use adl_storage::{Database, EntityTable};
use adl_types::WorkspaceMeta;
use serde::{Serialize, de::DeserializeOwned};

/// 分桶状态的公共形状：调用方只暴露 `workspaces` 的可变引用。
pub(crate) trait WorkspaceScopedState {
    type Bucket;

    fn workspaces_mut(&mut self) -> &mut HashMap<String, Self::Bucket>;
}

fn read_state<T: Default + DeserializeOwned>(db: &Database, key: &str) -> Result<T, AppError> {
    let Some(raw) = db.get_state(key)? else {
        return Ok(T::default());
    };
    match serde_json::from_str::<T>(&raw) {
        Ok(state) => Ok(state),
        Err(error) => {
            tracing::warn!(key, error = %error, "workspace_scoped_state: corrupt JSON, using empty state");
            Ok(T::default())
        },
    }
}

fn write_state<T: Serialize>(db: &Database, key: &str, state: &T) -> Result<(), AppError> {
    let raw = serde_json::to_string(state).map_err(AppError::from)?;
    db.put_state(key, &raw)
}

/// Keeps only workspace ids present in the `workspaces` table.
///
/// An empty table is treated as "not loaded yet" and skips pruning, matching the
/// store's construction-time safety rule: an empty reference set does not delete
/// everything.
fn prune_inactive<T: WorkspaceScopedState>(db: &Database, state: &mut T) -> Result<bool, AppError> {
    let workspaces: Vec<WorkspaceMeta> = db.list_entities(EntityTable::Workspaces)?;
    if workspaces.is_empty() {
        return Ok(false);
    }
    let active: HashSet<String> = workspaces.into_iter().map(|workspace| workspace.id).collect();
    let before = state.workspaces_mut().len();
    state.workspaces_mut().retain(|workspace_id, _| active.contains(workspace_id));
    Ok(state.workspaces_mut().len() != before)
}

/// Reads the state, prunes buckets whose workspace no longer exists, and writes
/// the pruned state back only when something was removed.
pub(crate) fn load<T>(db: &Database, key: &str) -> Result<T, AppError>
where
    T: Default + DeserializeOwned + Serialize + WorkspaceScopedState,
{
    let mut state = read_state::<T>(db, key)?;
    if prune_inactive(db, &mut state)? {
        write_state(db, key, &state)?;
    }
    Ok(state)
}

/// Prunes inactive buckets before writing, so a stale writer cannot resurrect them.
pub(crate) fn save<T>(db: &Database, key: &str, state: &mut T) -> Result<(), AppError>
where
    T: Serialize + WorkspaceScopedState,
{
    prune_inactive(db, state)?;
    write_state(db, key, state)
}

/// Removes one workspace's bucket immediately when the workspace is removed.
/// Returns whether a bucket existed.
pub(crate) fn remove_workspace<T: Default + DeserializeOwned + Serialize + WorkspaceScopedState>(
    db: &Database,
    key: &str,
    workspace_id: &str,
) -> Result<bool, AppError> {
    let mut state = read_state::<T>(db, key)?;
    if state.workspaces_mut().remove(workspace_id).is_none() {
        return Ok(false);
    }
    write_state(db, key, &state)?;
    Ok(true)
}
