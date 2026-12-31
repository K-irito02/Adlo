# 02: 右侧面板与壳几何（R0b）

**What to build:** 按旧版重建右侧 `ToolSwitcher` + 单工具宿主结构与壳几何：固定工具显示顺序（文件/变更/浏览器/终端/插件/设置）、图标/标签/快捷键提示/徽标、roving 键盘切换、每工具工具栏折叠、右面板最大化/还原、docked/overlay 宽度模式与拖拽 resize；左侧栏框架、clipboard/sysmon 宿主与宽度拖拽；窄屏与 640×480 不溢出；把现有 General/Environment 设置页迁入旧版设置布局并保持真实可用。

**Blocked by:** 01: 旧壳基线与共享标签模型（R0a）

**Status:** done

- [x] 右侧面板改为 ToolSwitcher + 单活动工具容器；六工具顺序严格为文件、变更、浏览器、终端、插件、设置；活动工具切换保留各自 toolbar 折叠状态，工具占位只包在当前活动工具内
- [x] ToolSwitcher：role/tablist、`a11y_selected` 选中态、help 中的工具名+旧版快捷键、旧版 glyph/icon、badge 槽位、hover/active；focus group 横向 focus_follows，ArrowLeft/Right/Home/End 与 type-select 生效；Tab 离开后 Shift+Tab 回到活动工具（测试断言实际 focused key）
- [x] 右面板几何：docked/partial-overlay/full-overlay 模式、3px 渐变 resize hit、drag resize（阈值触发 overlay）、最大化/还原、每工具工具栏折叠状态与按工具 key 保存均已实现；`ShellSnapshot` 包含 toolbar 折叠并完成 JSON round-trip/restore 测试；`GET/PUT /api/v1/ui-state` 写入 `ui-state.json`，revision 单调使并发 worker 的迟到旧写入被服务端忽略（ADR 0012；契约测试覆盖跨重启与乱序写入）
- [x] 左栏：真实内容宿主框架、宽度 180–260 拖拽（8px hit）、左右栏与最小窗口约束；clipboard history 与 sysmon 仍使用明确空态/占位与 `--%`，无假数据，R1 填入真实业务
- [x] 设置面板：General/Environment 已迁入旧版导航/内容宿主，header 41px、导航 160px/项 37px、内容地板 280px + 水平滚动、header 搜索展开/自动聚焦/`恢复全部默认`、Collapse 导航与工具条已实现且几何与旧版一致；其余组明确占位。General/Environment 正文行级样式暂沿用 M1 卡片/行样式，旧版设置行律、General 额外字段与分组重置作为 R8 收口范围登记在账本（不阻塞 R0 外框/共享模型）
- [x] 主题 light/dark：标题栏/左栏/右侧 ToolSwitcher/单工具宿主/入口页/设置外框使用旧版亮暗 token（`#f8f8f8` / `#141414`、`border-subtle`、hover/pressed、蓝紫橙 3px seam）；两侧 golden 与 old/new/diff 已更新；focus group 与标题栏菜单键盘流程已实测
- [x] 640×480 与窄屏：标题栏动作区保持 36px 固定组，tab strip 收缩；右面板按旧版规则进入 partial overlay、由左侧栏与中心计算 overlay；测试断言区域不越界、中心仍可用；settings 宽度不足时内容按旧版水平滚动而非伪收缩
- [x] 无头场景/脚本与亮暗 golden 覆盖：工具切换/键盘 roving/Tab 焦点归还、工具栏折叠、右栏最大化/overlay、左右栏 drag、titlebar 菜单、tags overflow、settings 迁移；old/new/diff 报告与账本更新（19 张 golden）
- [x] R0a 标题栏/标签条/菜单回归（30+ 项 lib 测试全过，含 R0a 测试）

**Evidence:**

- 旧版几何/style：`docs/parity/oracle/shell-styles-light.json`、`shell-styles-dark.json`、`shell-dom.json`、`shell-light.png`、`shell-dark.png`、`settings-{general,environment}-{light,dark}.png`；旧/新/差分见 `docs/parity/visual-parity/{shell,settings-general,settings-environment}/`
- 新几何：`shell` 1280×800 docked 左栏 `180×764`、中心 `720×764`、右栏 `900,36,380,764`、seam `900,36,3,764`、ToolSwitcher `903,36,377,31`；640×480 右栏 partial overlay `260,36,380,444`（代码/测试断言，树见 `docs/parity/evidence/r0-shell-640-tree.json`）
- 设置：`settings-panel {903,67,377,733}`、`settings-header {903,67,377,41}`、`settings-nav {903,108,160,692}`、`settings-content-host {1063,108,217,692}`、`settings-content {1063,108,280,692}`；header 按钮 `nav-toggle {911,73,28,28}`、`search-toggle {964,73,28,28}`、`reset {1174,73,98,28}`；导航项 37px；与旧版逐项一致
- 关键测试：`shell_scene_exposes_all_regions_and_panel_controls_collapse_and_expand`、`tools_and_settings_navigation_switch_placeholder_and_real_pages`、`legacy_panel_controls_resize_maximize_and_collapse_toolbar`、`legacy_overlay_geometry_initial_state`、`legacy_tool_switcher_and_center_tabs_rove_with_keyboard_and_select_on_focus`、`legacy_settings_header_toggles_search_and_reset_all`、`shell_regions_fit_and_do_not_overlap_at_640x480`
- golden：`shell-{light,dark}.png`、`shell-640x480-{light,dark}.png`、`shell-overlay-{light,dark}.png`、`shell-menu-light.png`、`shell-menu-view-light.png`、`shell-tabs-light.png`、`settings-general-{light,dark}.png`、`settings-environment-{light,dark}.png` 等 19 张；`node scripts/golden.mjs` 逐字节通过
- 自动化：`cargo test -p adlo-rune --lib`（32 通过）、`node scripts/scene-smoke.mjs`（6 场景通过）、`node --test scripts/*.test.mjs`（6 通过）、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo fmt --all -- --check`、`node scripts/check.mjs` 全步通过；完整输出见 `docs/parity/evidence/r0-check.log`；真实服务 `ui_state_survives_restart_and_ignores_older_revisions` 通过（`r0-ui-state-contract.log`）
- 真实进程联调：临时 `adlo-server` 的 `ui-state.json` 先写入 revision 1（leftCollapsed=true、rightWidth=420、activeTool=changes、带一个悬空 browser tab）；新 `adlo.exe`（无 `--scene`，仅 `ADLO_SERVER_URL`）启动后树中 `center-pane {0,36,860,764}`、`rightpanel {860,36,420,764}`、无 `leftbar`、仅有 `center-tab-center-9`（悬空 browser 被剪枝）；再用 `--script` 点击 `rightpanel-toolbar-toggle`，服务端 revision 变为 2 且 `toolbarCollapsed.changes=true`。证据：`r0-ui-state-tree.json`、`r0-ui-state.json`、`r0-ui-state-saved-tree.json`、`r0-ui-state-live.log`、`r0-ui-state-saved.log`
- 账本：`docs/parity/feature-ledger.md` R0 记录已把 persistence adapter 标为完成；General/Environment 正文行级视觉仍明确列为 R8 收口残差
