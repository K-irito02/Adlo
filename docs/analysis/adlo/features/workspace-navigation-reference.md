# 工作区导航与编辑器源码参照

本页只定位界面接线和易遗漏的分层；持久化、预览与文件访问的边界以 [工作区与检索](../../../architecture/current/workspace-and-retrieval.md) 和 [任务治理](../../../architecture/current/task-governance.md)为准。当前界面源码位于 `adlo/rune-app/src/`。

## 文件与变更导航

| 关注点 | 入口 | 核对方式 |
| --- | --- | --- |
| 文件树/变更树状态与渲染 | `workspace.rs` · `workspace_ui.rs` · `components.rs` | 列表更新、选择和实际打开目标是不同层；File tree 与 Changes tree 不互相回写；展开/刷新由 `/workspace/tree-children`、`/workspace/git/status` 驱动 |
| 右侧面板与工具切换 | `lib.rs` 的 `shell`/`State` 字段与 `shell.rs` | 工具切换不等于逻辑删除，切换文件区视图要保留展开与滚动；高亮来自显式选择或 active workspace，不拿“当前可见树第一项”代替 |
| 按目录加载与缓存 | `adlo/crates/workspace/src/tree.rs` · `adlo/crates/server/src/handlers/workspace.rs` | `list_tree_children` 的返回形状与 cache invalidation 在同一入口；目录展开、展开全部一层、刷新定位与检索各自有明确语义 |
| 拖拽/排序与多工作区 | `workspace.rs` / `workspace_ui.rs` 中排序与拖拽处理 · 后端 `adlo/crates/workspace/` | 排序纯函数先行；Rune 与后端同义，不能只改主 pane 而遗漏预览、兼容整树、复制/移动的 cache invalidation |

### 右侧面板导航与文件树

文件导航器承载多个子视图；切换文件区视图要保留展开与滚动。移除工作区后，其稳定 ID 不能继续成为有效高亮或持久化配置的目标。Rune 状态字段与持久化在 `State` / 数据根会话文件中，不复制旧 Store 切片。

排序辅助逻辑由文件树/变更树、书签/插件等复用；最后写入顺序、未建节点、重命名和同目录修改要按最新实际列表合并。源码断言应与行为回归成对，不能只用实现中的名字证明正确性。

## 编辑、差异与回写

`editor.rs` / `editor_ui.rs` 是 Rune 多标签 `TextEdit` 编辑器与 Markdown/媒体预览；`patch.rs` / `patch_ui.rs` 承载补丁集加载、hunk 决策与应用/回滚；`/workspace/change-preview` 提供差异内容。保存链见 `/workspace/update-file`、watcher 事件与脏态代际，确认当前文件、脏态、保存代际和回声归因；查看和冲突不是同一状态。

对应契约见 [工作区与检索](../../../architecture/current/workspace-and-retrieval.md) 与 [任务治理](../../../architecture/current/task-governance.md)。
