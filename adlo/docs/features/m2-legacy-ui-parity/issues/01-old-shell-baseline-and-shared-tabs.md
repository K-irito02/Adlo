# 01: 旧壳基线与共享标签模型（R0a）

**What to build:** 固定旧版 Oracle 证据链，并把新 Rune 标题栏/中心宿主按旧版结构重做：标题栏内 CenterTabStrip、Hamburger 文件/视图/帮助菜单、添加工作区入口、通知入口、面板折叠组、窗口控件与受保护拖拽车道；共享中心标签模型 `launcher/browser/terminal` 的创建/选择/关闭/悬空修复/持久化预留；入口页三项与 launcher 就地转换（未实现能力按 ADR 0011 明确禁用）。同时迁移左右面板折叠等已有真实动作。

**Blocked by:** None (R0 frontier)

**Status:** done

- [x] 旧版 dev/CDP 证据链：slot-2 `5537c38cc`、Vite 5175/CDP 9335 owner、启动/停止与归一化状态及 light/dark 截图、DOM/computed style 已记录到 `adlo/docs/parity/oracle/README.md`；证据链可用于 R1+ 继续采集
- [x] 标题栏结构按旧版：Hamburger 根菜单 140×100 + 分类子菜单 220px（视图子菜单 298px 高）、文件/视图/帮助的 hover/点击/Escape；CenterTabStrip 与后置 `+`；受保护拖拽车道；添加工作区/通知禁用占位；toggle-both/toggle-left/toggle-right；窗口最小化/最大化/关闭真实 `Tx` 调用与最大化态图标/标签反馈
- [x] 中心标签共享模型：`launcher/browser/terminal`、唯一 id、活动 id 修复、关闭活动标签选相邻/关闭最后一个补 launcher、`+` 新建 launcher；`ShellState::snapshot/restore` 提供 serde JSON 往返与悬空引用/重复 id 剪枝接口；`GET/PUT /api/v1/ui-state` 保存 `ui-state.json`（ADR 0012），bootstrap 首次还原，revision 单调防乱序
- [x] 中心内容宿主：launcher 显示旧版 244px 居中的统一入口页（DSH/浏览器/终端，DSH 行含 32px power 按钮），三项均按 ADR 0011 禁用并显示统一可见原因；browser/terminal 宿主显示明确占位，不伪造内容
- [x] 标签条键盘/焦点/hover/active/关闭：ToolSwitcher 与 CenterTabStrip 均使用 focus group + focus_follows，箭头/Home/End/type-select 选中；Tab 只停当前项并归还活动工具；关闭按钮独立可聚焦；溢出时 poll 通过 `Tx::scroll_into_view` 把活动标签滚入可见区；真实拖拽重排按 `drag.dx / (tab width + gap)` 计算目标并用 `CenterTabReorder` 改顺序，无假拖拽
- [x] 旧壳样式：使用旧版 SVG 图标（menu/close/plus/panel/tool/window/chevron 等）、旧版尺寸/间距/颜色 token 与文案；新代码仍为 Rune 原生实现和 `adlo` 前缀。壳与旧版旧图对照见 `docs/parity/visual-parity/shell/`
- [x] Rune 无头场景覆盖标题栏/标签条/入口页 light/dark、1280×800 与 640×480；Rust 运行时交互断言覆盖 `+`/切换/关闭/菜单 hover/Escape/面板折叠/键盘 roving/Tab 焦点归还/溢出滚入/真实拖拽重排；`scripts/r0-shell-{menu,menu-view,overlay,tabs}.json` 为无头操作脚本，golden 包含根菜单、视图子菜单与 8 标签溢出
- [x] 真实服务 Settings/Environment 仍从右侧设置工具进入；M1 reducer/服务端契约与 `cargo test --workspace` 回归通过（最终日志见下方）
- [x] 无头树/截图 golden 与旧版 old/new/diff 报告更新；对等账本 F-01/F-02/F-09 已更新，R0b 的持久化与几何项已收口（设置正文行级视觉后移 R8）

**Evidence:**

- 旧版证据：`adlo/docs/parity/oracle/README.md`、`shell-{light,dark}.png`、`shell-styles-{light,dark}.json`、`shell-dom.json`、`title-menu-light.png`、`title-menu-view-light.png`、`settings-{general,environment}-{light,dark}.png`
- 旧版 dev：`cd slot-2/adlo; $env:ADL_WEBVIEW_DEBUG_PORT='9335'; pnpm run dev:tauri`；`pnpm run dev:status` 记录 Vite `5175` / CDP `9335` owner `slot-2`；结束后 `pnpm run dev:stop`
- 新壳场景：`adlo/target/debug/adlo.exe --scene shell --theme light --size 1280x800 --scale 1 --snap ... --tree ...`；640×480 同命令加 `--theme dark`
- 新 golden：`rune-app/tests/golden/shell-{light,dark}.png`、`shell-640x480-{light,dark}.png`、`shell-overlay-{light,dark}.png`、`shell-menu-light.png`、`shell-menu-view-light.png`、`shell-tabs-light.png`（由 `node scripts/golden.mjs --update` 重生成并说明原因）
- 新旧对照：`node scripts/visual-parity.mjs --manual-old docs/parity/oracle --out docs/parity/visual-parity`；shell light/dark 报告为 complete，diff 0.1655/0.0726，剩余差异来自左栏/R1 与右侧 Files/R2 未实现内容；几何/标题栏/入口页边界对齐（见 `docs/parity/visual-parity/shell/{light,dark}/diff.png`）
- 自动化：`cargo test -p adlo-rune --lib` 32 项通过；`node scripts/scene-smoke.mjs` 6 场景通过；`node --test scripts/*.test.mjs` 6 项通过；`cargo clippy --workspace --all-targets -- -D warnings` 通过；`cargo fmt --all -- --check` 通过；`cargo test --workspace` 与真实 `adlo-server` 的 `ui_state_survives_restart_and_ignores_older_revisions` 契约测试通过
- 全量门禁：`node scripts/check.mjs` 全部通过（fmt/clippy/workspace tests/script tests/wasm/scene smoke/19 goldens），输出 `docs/parity/evidence/r0-check.log`；R0a 新树见 `docs/parity/evidence/r0-shell-tree.json`、`r0-shell-640-tree.json`
- 关键新测试：`legacy_titlebar_menu_opens_navigates_and_escape_dismisses`、`center_tabs_add_select_close_and_keep_a_launcher`、`legacy_tool_switcher_and_center_tabs_rove_with_keyboard_and_select_on_focus`、`legacy_center_tab_strip_reveals_the_active_tab_when_it_overflows`、`legacy_center_tab_drag_reorders_the_real_tab_order`、`shell_snapshot_round_trips_json_and_restores_saved_state`、`shell_restore_prunes_dangling_and_duplicate_tabs_and_repairs_active_id`、`bootstrap_restores_ui_state_and_shell_changes_persist_with_revision`
- 账本：`docs/parity/feature-ledger.md` 的 F-01 / F-02 / F-09 与 M2 R0 记录
