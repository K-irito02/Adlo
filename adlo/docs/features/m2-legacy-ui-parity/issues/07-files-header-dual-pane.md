# 07: R2c2a Files 上下文头部与双栏几何

**What to build:** 把 R2c1 的右栏纵向布局替换为旧版 `FilesPanel` 的上下文头部 + 180px 文件导航器 + 自适应编辑区双栏，并接入导航折叠、搜索模式切换和预览/编辑切换入口。预览本身和文件历史功能由 08 收口。

**Blocked by:** 06: R2c1 编辑器核心

**Status:** done

- [x] 旧版 Files 上下文头部（`rightpanel-toolbar`，40px）：导航器折叠/展开、分隔线、搜索模式切换、禁用态文件历史后退/前进、预览/编辑切换
- [x] 工作区名/刷新/打开文件夹移入 180px 导航器头部（34px）；导航器默认 180px、右侧 1px 分隔线，折叠后编辑区占满剩余宽度
- [x] 导航器树模式：紧凑两行文件操作入口、操作表单、真实文件树/空错加载态、选中行；编辑器在主区填充高度
- [x] 导航器搜索模式：搜索输入/模式/短筛选按钮/结果列表移入导航器，编辑区保持当前文件；清空/失败态在导航器内明确显示
- [x] 预览/编辑切换真实切换状态；预览实现前显示明确占位“预览将在后续切片接入”，不伪造预览
- [x] 真实服务端到端：搜索 mode 在导航器显示命中、编辑区保持；Ctrl+S 保存与切文件自动保存回归通过
- [x] Rune 交互/几何测试与 35 张 golden；旧版基线证据沿用 `docs/parity/oracle/shell-{light,dark}.png`

## 验证与证据

- `cargo test -p adlo-rune --lib` 46 项通过；新增 `r2c2_old_files_header_toggles_navigator_search_and_primary_preview`，断言头部按钮存在、导航器 180px、主区 197px、折叠后主区显著增宽、搜索模式替换树、预览占位切换。
- 场景/golden：`files-search` 改为导航器搜索模式；新增 `files-nav-collapsed-light.png`、`files-preview-placeholder-light.png`；`base/shell/leftbar/files-*` 因 Files 头部/双栏布局重新生成，gallery/settings/wizard 不变；golden 总数 35。
- 真实服务联调（临时数据根/工作区，脚本先关闭首启向导）：`r2c2-live-search-tree.json/.png`、`r2c2-live-edit-save-tree.json/.png`、`r2c2-live-autosave-tree.json/.png`；几何 `files-navigator {903,107,180,693}`、`files-primary {1083,107,197,693}`。
- 旧版依据：`files-panel-core.css` Files context `min-height: 40px`，navigator 默认 `180px`，`FileNavigatorShell` 树/搜索切换；`FilesPanel.tsx` 单活动编辑器。

## 移交 08/09/10/11（不在本票声称完成）

- 08 已收口文件历史后退/前进与文本/Markdown 基础预览；
- 09 已收口外部文件 watcher/外部修改提示；
- 10 已收口图片预览与媒体端点；11 接手 HTML 渲染/PDF/Office/音视频预览与更完整 Markdown、右键菜单/复制路径/行号/换行设置、搜索取消/排除过滤/加载更多、多工作区入口。
