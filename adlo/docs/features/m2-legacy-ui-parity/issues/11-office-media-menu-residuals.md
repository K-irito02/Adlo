# 11: R2c2d 文件菜单、搜索残差与多工作区入口

**What to build:** 在 R2c2c1 图片预览之上补齐剩余 HTML/PDF/Office/音视频预览、文件菜单与跨切片残差，完成 R2。

**Blocked by:** 10: R2c2c1 图片预览与工作区媒体端点

**Status:** done

- [x] Markdown 行内链接（渲染为“文本 (URL)”）与基础表格
- [x] 文件“更多”菜单（Rune PopupMenu）：复制相对路径、复制完整路径、自动换行切换（使用 `Tx::copy` 与真实编辑器 `nowrap` 状态）；菜单项按选中/编辑器状态禁用
- [x] 编辑器查找栏/查找下一个（循环选择匹配）与字体缩放（9–24px 菜单项）
- [x] 行号设置：默认开启、编辑器 gutter 与文本同步滚动；文件菜单可切换，自动换行默认关闭（对齐旧版 `files.lineNumbers=true` / `files.wordWrap=false`）
- [x] 搜索 UI 加载更多：`WorkspaceSearchMore` 按当前命中数作为 offset 请求下一页，文件名/内容结果追加并更新 `has_more`；导航器“加载更多”按钮与 loading 防重入
- [x] 搜索排除路径过滤：`WorkspaceFileSearchRequest.excludedPaths`、导航器排除输入（逗号/空白分隔）、适配器目录/后代剪枝、服务端与 Rune 请求断言
- [x] 搜索显式取消：请求 generation 令牌、取消递增 generation、忽略在途旧结果；导航器加载中显示取消按钮
- [x] 多工作区列表与导航器切换菜单：`GET /api/v1/workspace/list`、bootstrap/open 拉取注册列表、Rune PopupMenu 切换当前工作区；真实服务 A→B 切换通过
- [x] 跨工作区操作入口：移动/复制表单可选目标工作区，transport 发送 `targetWorkspacePath`；真实后端跨工作区复制/移动契约已覆盖
- [x] 多工作区列表侧栏（导航器可见列表、当前工作区高亮、点击切换）
- [x] 真实服务/临时文件契约、Rune 交互场景、亮暗 golden、旧版 CDP 对照；F-10/F-11/F-12/F-13 更新

## 说明

- R2c2c1 已交付图片媒体端点与图片预览；R2c2b1/R2c2b2 已交付历史、文本/Markdown 预览与外部 watcher；本票不重复建第二套编辑器/预览/watcher 状态。
- Round 11 已补搜索 UI 加载更多；Round 12 已补文件“更多”菜单、复制路径与自动换行；Rune 50 项测试通过（新增 `r2c2d_files_context_menu_copies_paths_and_toggles_word_wrap`），golden 37 张（Files/base/shell/leftbar 因更多按钮重新生成）。
- 续作已补多工作区列表/切换菜单（Rune 51 项测试通过，真实服务切换 A→B）；多工作区侧栏与跨工作区操作入口仍待完成。
- 续作已补搜索排除路径过滤（服务端/适配器/Rune 输入与测试）；搜索显式取消仍待完成。
- 续作已补编辑器查找与字体缩放；Rune 52 项测试通过。
- 续作已补搜索显式取消（generation 防陈旧结果覆盖）。
- 续作已补行号显示并校正自动换行默认关闭；Rune 52 项测试通过。
- 续作已补跨工作区操作目标选择与 Markdown 行内链接；Rune 54 项测试通过。
- 续作已补 Markdown 基础表格；Rune 54 项测试通过。
- 续作已补导航器多工作区列表侧栏（与切换菜单同源）。
- 旧版 Files 头部历史按钮已启用；本票延后项（HTML/PDF/Office/音视频预览、Markdown 代码高亮、每工作区独立展开树/DnD/工作区管理菜单）已移入 `issues/12`，需要在平台/浏览器渲染能力就绪后接回。
