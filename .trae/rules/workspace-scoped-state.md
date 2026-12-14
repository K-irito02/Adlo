---
description: 按 workspaceId 持久化的 UI 状态必须工作区分桶、删除即清、读写剪枝
globs: adlo/frontend/src/**,adlo/crates/server/src/**,adlo/crates/types/src/**
alwaysApply: false
---

# 按工作区持久化的状态（Workspace-Scoped State）

适用于任何以 `workspaceId` 为键、写入 SQLite `app_state`、数据根文件或前端持久层的 UI 状态。首个实现与参考：`crates/server/src/workspace_scoped_state.rs`（信封 / JSON / 剪枝的唯一实现）及其首个消费者 `crates/server/src/git_vis_branch_label_state.rs`；前端同形状 store 见 `adlo/frontend/src/shared/workspaceScopedStore.ts`。

## 强制要求

1. **工作区分桶**：状态存储形如 `{ workspaces: Record<workspaceId, ...> }`。不要把 workspaceId 当普通字符串混进全局表；颜色 / 顺序等子表也必须归属工作区，避免“无主名字”累积。
2. **删除即清**：工作区删除、从侧栏移除或被 purge 的同一条路径必须删除该 workspaceId 的条目。清理失败只记 `warn`，不得回滚工作区删除主流程。
3. **读写剪枝**：读取与写入都按当前 `workspaces` 表 id 集合剪枝；写入前先剪枝，防止旧客户端或并发写入复活已删工作区。
4. **空集跳过**：`workspaces` 表为空时跳过剪枝（构造期 / 未加载不代表全删）。
5. **测试覆盖**：必须有“读取剪枝幽灵工作区”“删除工作区后条目消失”“空 workspaces 表不误删”三类用例。
6. **统一入口**：同一状态只允许一个 load/save/remove 模块；路由、侧栏删除路径与测试都调用它，不各写一份 JSON 读写。
