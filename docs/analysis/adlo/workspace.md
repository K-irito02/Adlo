# 工作区与 Git 变更源码

当前设计见 [工作区与检索](../../architecture/current/workspace-and-retrieval.md)。本页只给实现入口。

## 工作区服务

[crates/workspace/src/](../../../adlo/crates/workspace/src/) 的打开、树/搜索、快照与分支分别由检测、缓存、watch 和 Git 子模块实现。命令入口在 [workspace.rs](../../../adlo/src-tauri/src/commands/workspace.rs) 与 [server handlers](../../../adlo/crates/server/src/handlers/)，类型在 `frontend/src/shared/ipc/workspace.ts`；共享 WebView 调用走桥接，GUI Action 与选择器在 [前端状态](../../../adlo/frontend/src/app/stores/actions/workspaceActions.ts)与 `stores/slices/workspaceSlice.ts`。多工作区内存树与结构逻辑由 `features/{multi-workspace,workspace-file-tree,workspace-changes-tree,tree,file-tree}` 分层；具体的控件 wiring 见 [导航与编辑器](./features/workspace-navigation-reference.md)。

工作区身份、打开/关闭、窗口绑定、生命周期、树展开与新建目录不走同一入口。字段、update 模式和 create 路径判断均由 handler 处理，Renderer 不能直接调文件系统。Git subprocess 通过私有 helper 清除 `GIT_*`，长操作和显示时序按类型区分；取消/超时不能悄悄等同于操作已被用户撤销。

## 编辑器与变更

`features/diff-viewer` 是内联/并排差异，`features/editor` 是 CodeMirror 编辑与适配，`features/patch-review` 是 hunk 决策组件；三者不互相包含宿主职责。差异视图的成本分档在 `diffCostTier.ts`，重型确认与实际渲染入口由 `DiffViewer` 持有；分档与预览差异范围算法不是同一层，前者不按 DP 单元数决定是否展示。

- **变更请求**：文本/媒体与办公资源链用同义请求代际，处理取消、旧响应与路径切换；见 [工作区设计](../../architecture/current/workspace-and-retrieval.md)。定位或保存有误时先分清磁盘回调、编辑器缓冲区、Store 快照。含 watcher 自写回声的流程见 [编辑器存盘边界](../../../docs/adr/0016-editor-save-pipeline-boundary.md)。
- **服务端**：`crates/change-engine` 的 patch create/apply、snapshot/revert、文档 patch、validation 和语言识别各有输入输出；读 `PatchProposal` 的类型定义与 `patch_create`/`patch_apply` 调用方确认形状，不从界面字段倒推。当前受控审批/原文件验证/失败恢复边界归 [任务治理](../../architecture/current/task-governance.md)，不能从单个 helper 推断系统自动提权。
- **快照与审查**：Git 快照、JSON/SQL 快照、文档预览与测试夹具不是同一持久化类型。先查 caller 与表/路由，`patch.ts`、`snapshot.ts` 只表示跨端契约；不要因为目录都叫 patch 就合并其所有权。

## 文件访问边界

读文件、内容/文件名检索、媒体 Range 与写盘有各自的入口。页面内部快捷键和拖放也不改变最终路径：文件访问经工作区身份或隔离路径，在落盘、放弃和复制时重新用现行约束校验。源码的回归入口见 [验证与边界](./operations.md#验证入口)。
