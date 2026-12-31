# 09: R2c2b2 外部文件监听与外部修改提示

**What to build:** 服务端监听当前工作区外部磁盘变化并广播 `workspace.file.changed`，Rune 收到外部修改事件后刷新已展开文件树，并在当前编辑器头部标记“磁盘已修改”；保存冲突仍由 `expectedModifiedAt` 保护。

**Blocked by:** 08: R2c2b1 文件历史与文本/Markdown 预览

**Status:** done

- [x] `adlo-adapters` 新增 notify 7 watcher：递归监听、跳过 `.git`、输出规范化相对路径与 `created/updated/renamed/deleted`
- [x] 服务端 `ServerState` 持有当前工作区 watcher；启动恢复、`/workspace/open|add`、`/workspace/clear-current` 同步启动/替换/停止；当前工作区切换时替换监听
- [x] watcher 事件通过 `workspace.file.changed` 广播，payload 为 `{operation:"external", kind, path, lastModifiedAt:null}`
- [x] Rune 事件处理：外部修改当前文件时设置 `FileEditor.external_change`，头部显示“磁盘已修改”；文件树刷新 root 与所有已展开目录；保存成功/重新加载后清除标记
- [x] 真实服务失败保护保留：外部修改后编辑器草稿不丢，保存仍按 old `expectedModifiedAt` 返回 409
- [x] 服务端契约测试：`external_workspace_file_changes_emit_external_event`；Rune 测试覆盖外部标记与渲染；真实服务联调在服务运行时从磁盘改写当前文件，Rune 显示“磁盘已修改”

## 验证与证据

- `cargo test -p adlo-server --test contract external_workspace_file_changes_emit_external_event` 通过。
- Rune `cargo test -p adlo-rune --lib` 47 项通过；外部事件断言 `Effect::WorkspaceTree` 并设置 `external_change`，UI 断言 `files-editor-external`。
- 真实服务联调（临时数据根/工作区）：启动服务打开工作区、Rune 打开 `src/main.rs` 后，在服务外部向磁盘追加注释；Rune 收到事件并显示 header“磁盘已修改”，磁盘与编辑器内容分别保留。证据 `r2c2c-live-external-tree.json/.png`。

## 移交 10/11（不在本票声称完成）

- 10 已收口图片预览与工作区媒体端点；
- 11 接手 HTML 渲染/PDF/Office/音视频与更完整 Markdown、文件右键菜单/复制路径/行号/换行设置、搜索取消/排除过滤/加载更多、多工作区入口与跨工作区操作。
