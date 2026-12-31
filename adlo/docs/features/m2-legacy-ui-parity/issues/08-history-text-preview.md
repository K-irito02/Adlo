# 08: R2c2b1 文件历史与文本/Markdown 预览

**What to build:** 把 R2c2a 的预览占位升级为真实文本/Markdown 预览，并把禁用态文件历史按钮接成真实后退/前进栈；二进制/办公/媒体预览和文件菜单留给 09。

**Blocked by:** 07: R2c2a Files 上下文头部与双栏几何

**Status:** done

- [x] 文件历史栈：打开文件成功时记录、回退后打开新文件裁剪前向历史、同路径不重复；后退/前进按钮按栈状态启用/禁用
- [x] 历史导航前自动保存 dirty 草稿；保存失败/冲突时中止导航并保留当前草稿；成功后读取目标文件并在加载成功时提交历史索引
- [x] Markdown 基础预览：标题、段落、无序列表、引用、分隔线、围栏代码块、行内强度/代码标记清理；滚动区域填充编辑区
- [x] 纯文本/代码只读预览走等宽文本；预览模式页脚显示“预览模式”，编辑切换返回原草稿
- [x] 二进制/办公/媒体/压缩包等保持明确的“此文件类型预览将在后续切片接入”空态，不伪造内容
- [x] 真实服务：历史后退回到前一个文件；README Markdown 预览真实渲染标题/列表/正文
- [x] Rune 47 项测试、36 张 golden（新增 `files-markdown-preview-light.png`、`files-preview-code-light.png`，移除旧 placeholder golden）

## 验证与证据

- 新增 `r2c2_file_history_records_truncates_and_autosaves_before_navigation`：记录/截断/后退/前进、dirty 自动保存、失败中止语义；`r2c2_old_files_header_toggles_navigator_search_and_primary_preview` 更新为真实文本预览与 unsupported 断言。
- 真实服务端到端（临时数据根/工作区）：`r2c2b-live-history-tree.json/.png` 后退后编辑区回到 `src/main.rs`；`r2c2b-live-preview-tree.json/.png` 打开 README 并切换预览后出现 `files-preview-markdown`、标题/列表。
- `files-preview-code-light.png` 覆盖代码只读预览，`files-markdown-preview-light.png` 覆盖 Markdown 标题/列表/代码块。

## 移交 09/10/11（不在本票声称完成）

- 09 已收口外部文件 watcher/外部修改提示；10 已收口图片预览与媒体端点；
- 11 接手 HTML 渲染/PDF/Office/音视频与更完整 Markdown、文件右键菜单/复制路径/行号/换行设置、搜索取消/排除过滤/加载更多、多工作区入口与跨工作区操作。
