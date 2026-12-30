# 01: 壳区域框架态垂直切片

**What to build:** 在 Rune 应用中交付清晰细线划分的壳区域框架：外层标题栏、左栏、中间区、右侧面板，左栏上中下三区与右侧面板内部五区均有稳定区域 key 与占位内容；支持左右栏折叠、右侧导航六工具占位切换并进入设置面板占位，亮暗主题立即生效，640×480 不溢出，并有无头场景树、交互脚本与亮暗截图 golden。

**Blocked by:** 05: M0 收口验证（m0-foundation）

**Status:** ready-for-agent

- [ ] 外层四区、左栏三区、右侧面板五区全部实现，`--scene shell --tree` 含 `shell-root`、`titlebar`、`leftbar`、`leftbar-clipboard-header`、`leftbar-clipboard-body`、`leftbar-sysmon`、`center-pane`、`rightpanel`、`rightpanel-nav`、`rightpanel-toolbar`、`rightpanel-sidebar-upper`、`rightpanel-sidebar-lower`、`rightpanel-main`
- [ ] 区域边界使用 1px 细线与设计系统边框 token，不使用粗边框或卡片填色
- [ ] 几何基线落实：标题栏 36；左栏默认 180（min 180 / max 260）；右栏默认 380（min 280 且不超过窗口宽 50%）；导航栏高 30 且按钮 30×30 直角；工具栏高约 40（最小 30）
- [ ] 占位内容就位：中间区入口页占位框架；左栏剪贴板历史占位标题/空态与系统监控头部/CPU/内存标签；右侧导航栏六个工具切换占位图标（文件、变更、浏览器、终端、插件、设置）与折叠/展开控制，点击设置进入设置面板占位，切换其他工具保留右侧四区框架并显示当前工具名
- [ ] 左右栏可通过按钮折叠/展开；主题切换后背景、文字与细线立即生效
- [ ] 640×480 下无区域溢出或重叠，窄屏按断点收缩
- [ ] `--scene shell` 无头树与脚本点击断言通过，亮/暗截图生成 golden 回归
