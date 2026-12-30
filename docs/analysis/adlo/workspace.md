# 工作区与 Git 变更源码

当前设计见 [工作区与检索](../../architecture/current/workspace-and-retrieval.md)。本页只给实现入口。

## 工作区服务

[crates/workspace/src/](../../../adlo/crates/workspace/src/) 的打开、树/搜索、快照与分支分别由检测、缓存、watch 和 Git 子模块实现。服务端入口在 [server handlers](../../../adlo/crates/server/src/handlers/)，请求/响应类型在 `crates/types/` 与领域 crate；Rune 客户端消费在 `adlo/rune-app/src/workspace.rs` / `workspace_ui.rs` / `transport.rs`。界面控件与编辑器接线见 [导航与编辑器](./features/workspace-navigation-reference.md)。

工作区身份、打开/关闭、窗口绑定、生命周期、树展开与新建目录不走同一入口。字段、update 模式和 create 路径判断均由 handler 处理，Rune 客户端不能直接调文件系统。Git subprocess 通过私有 helper 清除 `GIT_*`，长操作和显示时序按类型区分；取消/超时不能悄悄等同于操作已被用户撤销。

## 编辑器与变更

Rune 文本编辑器与差异/预览视图位于 `adlo/rune-app/src/editor.rs` / `editor_ui.rs`；补丁审查位于 `patch.rs` / `patch_ui.rs`（`/patch/:id` 加载补丁集、逐 hunk 决定、应用/回滚）。服务端 `crates/change-engine` 负责 patch create/apply、snapshot/revert、文档 patch、validation 与语言识别，读 `PatchProposal` 的类型定义与 `patch_create`/`patch_apply` 调用方确认形状，不从界面字段倒推。

- **变更请求**：文本/媒体与办公资源链共用请求代际，处理取消、旧响应与路径切换；见 [工作区设计](../../architecture/current/workspace-and-retrieval.md)。定位或保存有误时先分清磁盘回调、编辑器缓冲区与 Rune `State` 快照。含 watcher 自写回声的流程见 [编辑器存盘边界](../../adr/0016-editor-save-pipeline-boundary.md)。
- **服务端**：`crates/change-engine` 的 patch create/apply、snapshot/revert、文档 patch、validation 和语言识别各有输入输出；当前受控审批/原文件验证/失败恢复边界归 [任务治理](../../architecture/current/task-governance.md)，不能从单个 helper 推断系统自动提权。
- **快照与审查**：Git 快照、JSON/SQL 快照、文档预览与测试夹具不是同一持久化类型。先查 caller 与表/路由，`patch.ts`、`snapshot.ts` 只表示历史跨端契约记录；不要因为目录都叫 patch 就合并其所有权。

## 文件访问边界

读文件、内容/文件名检索、媒体 Range 与写盘有各自的入口。Rune 客户端快捷键和拖放也不改变最终路径：文件访问经工作区身份或隔离路径，在落盘、放弃和复制时重新用现行约束校验。源码的回归入口见 [验证与边界](./operations.md#验证入口)。
