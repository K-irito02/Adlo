# 01: 壳区域框架态垂直切片

**What to build:** 在 Rune 应用中交付清晰细线划分的壳区域框架：外层标题栏、左栏、中间区、右侧面板，左栏上中下三区与右侧面板内部五区均有稳定区域 key 与占位内容；支持左右栏折叠、右侧导航六工具占位切换并进入设置面板占位，亮暗主题立即生效，640×480 不溢出，并有无头场景树、交互脚本与亮暗截图 golden。

**Blocked by:** 05: M0 收口验证（m0-foundation）

**Status:** done (2026-12-31)

- [x] 外层四区、左栏三区、右侧面板五区全部实现，`--scene shell --tree` 含 `shell-root`、`titlebar`、`leftbar`、`leftbar-clipboard-header`、`leftbar-clipboard-body`、`leftbar-sysmon`、`center-pane`、`rightpanel`、`rightpanel-nav`、`rightpanel-toolbar`、`rightpanel-sidebar-upper`、`rightpanel-sidebar-lower`、`rightpanel-main`
- [x] 区域边界使用 1px 细线与设计系统边框 token，不使用粗边框或卡片填色
- [x] 几何基线落实：标题栏 36；左栏默认 180（min 180 / max 260）；右栏默认 380（min 280 且不超过窗口宽 50%）；导航栏高 30 且按钮 30×30 直角；工具栏高约 40（最小 30）
- [x] 占位内容就位：中间区入口页占位框架；左栏剪贴板历史占位标题/空态与系统监控头部/CPU/内存标签；右侧导航栏六个工具切换占位图标（文件、变更、浏览器、终端、插件、设置）与折叠/展开控制，点击设置进入设置面板占位，切换其他工具保留右侧四区框架并显示当前工具名
- [x] 左右栏可通过按钮折叠/展开；主题切换后背景、文字与细线立即生效
- [x] 640×480 下无区域溢出或重叠，窄屏按断点收缩
- [x] `--scene shell` 无头树与脚本点击断言通过，亮/暗截图生成 golden 回归

**Evidence (2026-12-31):**

- `node scripts/scene-smoke.mjs`：shell 78 elements，全部 13 个区域 key 通过；`cargo test -p adlo-rune --lib shell_scene_exposes_all_regions_and_panel_controls_collapse_and_expand` 覆盖左右栏折叠/展开、右侧 `rightpanel-expand` 与框架恢复；`tools_and_settings_navigation_switch_placeholder_and_real_pages` 覆盖六个工具切换、设置入口、右侧五区框架跨工具保留。
- 1px 边框均使用 `tokens.border`；标题栏/左栏/右面板/内部区域无粗边框、无卡片填色。
- 几何：`design/theme.rs` 常量由单测锁定；`shell_regions_fit_and_do_not_overlap_at_640x480` 断言 titlebar 640×36、leftbar 180、rightpanel 280–320（窗口 50% 上限）、center 可用且相邻边界精确衔接、所有区域不超出 640×480。
- 占位内容：左栏 `剪贴板历史/暂无剪贴板历史/系统监控/CPU/内存`；中间入口页；右栏工具切换 `nav-files/changes/browser/terminal/plugins/settings`，设置工具进入 12 组设置导航与 General 页面。
- 截图 golden：`rune-app/tests/golden/shell-light.png`、`shell-dark.png`（1280×800，scale 1），`node scripts/golden.mjs` 逐字节通过。真实服务 `base` 树见 `adlo/docs/parity/evidence/live2-base.log` / `adlo/docs/parity/evidence/live2-base-tree.json`。
