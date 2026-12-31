# 06: R2c1 编辑器核心（编辑 / 保存 / 自动保存 / 冲突）

**What to build:** 在 R2b 文件读写契约之上交付可用的文本编辑器。旧版 `FilesPanel` 实际只有一个活动编辑面：`openTabs` 只是持久化元数据，旧版注释明确 `removeOpenTab` 无消费方（文件标签尚不可关闭），所以本票不新增与旧版基线不符的视觉标签条。切换文件前旧版会先 `saveDirtyEditors`，失败/冲突时中止切换；本票沿用这一语义。

**Blocked by:** 05: R2b 文件操作、搜索与大纲

**Status:** done

- [x] 单活动编辑缓冲区：保留磁盘原始内容、`lastModifiedAt`、`TextEdit` 草稿、dirty/saving/error/conflict 状态；键盘输入经 `on_input_change` 即时更新 dirty
- [x] 多行文本编辑：Rune 原生 `TextEdit` 提供选择、undo/redo、换行；`return_inserts_newline(true)` 使普通 Return 换行，Ctrl/Cmd+S 与保存按钮保存
- [x] 保存通过 `POST /api/v1/workspace/update-file` 携带 `expectedModifiedAt`；成功更新基线并保留编辑器，冲突 409 保留草稿、显示错误与“重新加载磁盘版本”
- [x] 切换文件时自动保存 dirty 缓冲区，保存失败/冲突则中止切换；有 dirty/saving 缓冲时阻止文件操作表单，避免静默丢失草稿
- [x] `workspace.file.changed` 事件改为只刷新根文件树，不再重置当前编辑器；R2b 的 API 写操作仍通过自身结果刷新工作区
- [x] Rune 交互/reducer 测试、真实服务编辑保存与切文件自动保存端到端证据；更新 golden 至 33 张

## 验证与证据

- `cargo test -p adlo-rune --lib` 45 项通过；新增 `r2c_editor_save_conflict_autosave_switch_and_reload_are_safe`、`r2c_editor_renders_dirty_marker_save_button_and_offline_error`。
- 场景 `files-preview` 由只读文本占位改为真实编辑器；新增 golden `files-editor-dirty-light.png`；`files-*` 8 张旧 golden 因编辑器/页脚文案变化重新生成，当前 golden 总数 33。
- 真实服务端到端（临时数据根 + 临时工作区，脚本先关闭首启向导）：
  - `scripts/r2c-live-edit-save.json`：打开 `src/main.rs`、替换全文、Ctrl+S；磁盘内容变为 `fn main() { println!("r2c live save"); }`，编辑器保持打开且 dirty 标记消失，出现“文件已保存” toast。证据 `r2c-live-edit-save-tree.json/.png`。
  - `scripts/r2c-live-autosave.json`：编辑 `src/main.rs` 后点击 `README.md`；磁盘 `src/main.rs` 变为 autosave 内容，编辑器切换到 `README.md`。证据 `r2c-live-autosave-tree.json/.png`。
- 复现的旧版行为依据：`slot-2` `FilesPanel.tsx` 为单活动编辑器 + `FileNavigatorShell`；`editorActions.ts` 的 `openFile` 先 `saveDirtyEditors`，失败且目标仍有草稿则中止；`removeOpenTab` 注释确认无关闭标签消费方。

## 移交 07/08/09/10/11（不在本票声称完成）

- 07 已收口旧版 Files 上下文头部（导航折叠/搜索切换/预览编辑切换占位）与导航器/编辑器双栏几何；
- 08 已收口文件历史前进/后退与文本/Markdown 基础预览；09 已收口外部 watcher/外部修改提示；10 已收口图片预览；11 接手其余媒体/办公预览、右键菜单、搜索取消/排除过滤/加载更多、多工作区入口。
