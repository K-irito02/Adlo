# Adlo 全面迁移 Rune Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 把 Adlo 主桌面壳从 Tauri 2.x + React/Zustand 全面迁移到 Rune（桌面 + wasm32 同源），最终移除 Tauri/React 壳并保留 `adl-server`/Rust 后端；本计划先落地首个可运行切片「壳基座」。

**Architecture:** Rune 壳（`adlo/rune-app`）模块化承载主题 token、全量 i18n 词典（从 React 词典生成）、快捷键/命令、壳状态与公共组件；后续切片逐域替换 React 面板并经 `adl-server` 本地 HTTP/WS 消费业务后端。过渡期 Tauri/React 壳冻结新功能，旧测试作为对等验收基线。

**Tech Stack:** Rust stable 1.99 + Rune (`anomalyco/rune` dev `5696bba4`, MIT) + `adl-server` HTTP/WS；既有 React/TypeScript/Vitest 仅作对等验收基线（冻结、最终删除）。

**Spec:** `docs/superpowers/specs/2026-12-30-adlo-full-rune-migration-design.md`

## Global Constraints

- 分支固定 `slot-1`（用户已批准复用）；不新建/切换分支；不 `push`。
- Rune 钉 `anomalyco/rune` `dev` rev `5696bba4`；不引入新 Rune pin。
- 1:1 对等基线：视觉/交互/文案以现有 `adlo/frontend` 为准；设计 token 逐值取自 `frontend/src/styles/{tokens,themes}.css`，i18n 取自 `frontend/src/app/i18n/{zh-CN,en-US}`。
- 保留 `adl-server`/Rust crates；Tauri-only 能力最终下沉 `adl-server` 或由 Rune 原生承担；最终不保留 Tauri 依赖。
- 桌面 + Web 同源：每个切片 `cargo check -p adlo-rune --target wasm32-unknown-unknown` 通过；桌面功能对等优先，wasm 按能力降级。
- 文案走 i18n：新 UI 用 key 查词典；动态数据用 `raw_text` + 显式拼接；`check-rune-i18n` 必须通过。
- 文件大小：新 Rune 模块单文件非测试代码 ≤800 行；测试放同文件 `#[cfg(test)]` 或兄弟文件。
- 每片验证：`cargo test -p adlo-rune --lib`、`cargo clippy -p adlo-rune --all-targets -- -D warnings`、wasm32 check、无头 `--scene`/`--tree`/`--snap`、`pnpm --dir adlo run check:fast`；候选收口跑完整 `check:changed`；按 `root-cause-to-close` P3→P4（R1/R2 零问题）→P5→P6。

## Review Focus

- 亮/暗主题 token 与 `themes.css` 原值漂移（例如 `#f8f8f8`/`#141414`/accent）——由 `theme.rs` 单测锁定关键值。
- 全量 i18n key 在 zh-CN/en-US 两侧缺失或生成漂移——由 `gen-rune-i18n --check` 与 Rust 单测锁定。
- 快捷键在焦点位于输入框时误吞字符（全局 `on_key_capture` 必须让文本输入优先）——由 `commands.rs` 纯分派测试与无头脚本验证。
- 面板折叠/工具切换后状态错位或中心标签失配——由 `shell.rs` 状态测试与无头交互断言锁定。
- 既有 Rune 能力（首启向导、环境设置、文件与变更、终端、浏览器）在套壳后不可达或 key/场景破坏——由既有单测与 `--scene wizard/ready/workspace/terminal/browser` 场景回归锁定。

---

## 路线图（tickets）

- [x] **Slice 0：决策落盘** — 规格 / 计划 / ADR 0074 / 进度 / GLOSSARY。
- [x] **Slice 1：壳基座**（本计划 Task 1–6）。
- [x] **Slice 2：工作区与文件** — 工作区打开/添加/侧栏、懒加载文件树、变更树、文件操作、搜索分页、大纲、多工作区、事件刷新。
- [x] **Slice 3：编辑器 / 差异 / 预览** — 文本编辑/高亮/折叠/查找/保存管线、inline/side-by-side diff、补丁审查、Markdown/PDF/Office/媒体预览。
- [x] **Slice 4：终端** — 自建渲染器、多标签/分屏/菜单/搜索/壳/WSL/会话恢复、wasm 降级。
- [x] **Slice 5：设置全集 + Harness** — 12 组设置逐组对等；DSH/OpenCode 版本管理/来源/运行态/端口/认证。
- [x] **Slice 6：浏览器对等** — CEF 协议与浏览器 UI 对等清单逐项验收。
- [x] **Slice 7：周边功能** — Git 可视化、剪贴板历史、系统监控、关于/更新、插件面板。
- [x] **Slice 8：移除 Tauri / React** — 原生能力下沉/原生化、删除 `frontend`/`src-tauri` 与 Tauri 依赖、构建/发布/门禁/E2E/文档迁移。

---

## Slice 1：壳基座

**Files:**
- Create: `adlo/rune-app/src/theme.rs`
- Create: `adlo/rune-app/src/commands.rs`
- Create: `adlo/rune-app/src/shell.rs`
- Create: `adlo/rune-app/src/components.rs`
- Create: `adlo/rune-app/src/i18n_catalog.rs`（生成）
- Create: `adlo/scripts/gen-rune-i18n.mjs`、`adlo/scripts/gen-rune-i18n.test.mjs`
- Modify: `adlo/rune-app/src/i18n.rs`、`adlo/rune-app/src/lib.rs`、`adlo/rune-app/README.md`

**Interfaces:**
- `theme::ThemeMode::{System, Light, Dark}` + `ThemeMode::resolve(self, system_dark: bool) -> bool` + `Theme::new(dark: bool) -> Theme`（含 `bg/card/text/text_secondary/border/accent/hover` 等与 `themes.css` 对应字段）+ 尺寸常量 `TITLEBAR_HEIGHT=36.0`、`SIDEBAR_WIDTH=260.0`、`SIDEBAR_COLLAPSED_WIDTH=48.0`、`RIGHT_PANEL_MIN=280.0`。
- `i18n::Lang`；`i18n::t(key: &str) -> String`、`i18n::t_lang(lang: Lang, key: &str) -> String`、`i18n::keys() -> &'static [(&'static str, &'static str, &'static str)]`。
- `commands::CommandId`（`WorkspaceNew` 等）、`commands::command_for(&KeyEvent) -> Option<CommandId>`、`commands::default_keybind(CommandId) -> &'static str`。
- `shell::ToolId::{Files, Changes, Browser, Terminal, Plugins, Settings}`、`shell::CenterTabKind::{Launcher, Terminal, Browser}`、`shell::ShellState`（`left_collapsed`、`right_collapsed`、`active_tool`、`center_tabs`、`center_active`、`hamburger_open`、`settings_group`、`toasts`、`toast_seq`）与状态方法（`toggle_left/right/both`、`open_tool`、`open_center`、`select_center`、`close_center`、`push_toast`、`dismiss_toast`）。
- `components::{icon_button, menu_button, panel_card, toast_region}` 等渲染辅助，返回 `El`。

### Task 1: Adlo 主题 token

- [ ] **Step 1: 写失败测试** — `theme::tests::light_and_dark_tokens_match_css`：断言 `Theme::new(false).bg == Color::srgb(0xf8f8f8)`、`Theme::new(true).bg == Color::srgb(0x141414)`、亮/暗 `text`（`0x222222`/`0xd8d8d8`）、`accent`（`0x2563eb`/`0x60a5fa`）、`surface_raised`（`0xffffff`/`0x1c1c1c`）；`theme_mode_resolves_system`：`ThemeMode::System.resolve(true)==true`、`Dark.resolve(false)==true`、`Light.resolve(true)==false`；尺寸常量断言 `36.0/260.0/48.0/280.0`。
- [ ] **Step 2: 运行测试确认 RED** — `cargo test -p adlo-rune --lib theme`（模块不存在失败）。
- [ ] **Step 3: 实现 `adlo/rune-app/src/theme.rs`** — 对照 `tokens.css` + `themes.css` 亮/暗值填字段；`Theme::new` 按 `dark` 选择；`ThemeMode::from_env()` 读 `ADLO_THEME`（`light|dark|system`，默认 system）。
- [ ] **Step 4: 运行测试 GREEN**。
- [ ] **Step 5: 提交** — `feat(rune): add Adlo design tokens theme`。

### Task 2: 全量 i18n 词典与 key 查询

- [ ] **Step 1: 写失败测试**
  - `gen-rune-i18n.test.mjs`：`extractDictionary('zh-CN')`/`('en-US')` key 集合一致且 ≥2,000；`menuFile` 分别 `'文件'`/`'File'`；`renderCatalog` 输出含 `("menuFile", "文件", "File")` 并对引号/反斜杠/换行做 Rust 转义。
  - `i18n::tests`：`t_lang(Lang::EnUs, "menuFile") == "File"`、`t_lang(Lang::ZhCn, "menuFile") == "文件"`、未知 key 返回 key 本身；`catalog_has_expected_shell_keys` 断言 `settingsLanguage/settingsTheme/panelToggleLeft/panelToggleRight/toolFiles/toolSettings` 存在。
- [ ] **Step 2: 运行测试确认 RED** — `node --test adlo/scripts/gen-rune-i18n.test.mjs`、`cargo test -p adlo-rune --lib i18n`。
- [ ] **Step 3: 实现生成脚本** — 用 `frontend/node_modules/typescript` 解析 `frontend/src/app/i18n/{zh-CN,en-US}/*.ts` 对象字面量（剥离 `as const`/`satisfies`），按 key 排序输出 `i18n_catalog.rs` 的 `pub static CATALOG: &[(&str, &str, &str)]`；`--check` 对比现有文件；新增 `i18n:generate` / `i18n:check` 到 `adlo/package.json`（或在 README 记录 `node scripts/gen-rune-i18n.mjs`）。
- [ ] **Step 4: 生成 `i18n_catalog.rs` 并扩展 `i18n.rs`** — 二分查找 `t_lang`；保留原有 `tr*` 兼容层。
- [ ] **Step 5: 运行测试 GREEN**。
- [ ] **Step 6: 提交** — `feat(rune): generate full zh-CN/en-US i18n catalog`。

### Task 3: 命令与快捷键分派

- [ ] **Step 1: 写失败测试** — `commands::tests`：
  - `mod+shift+comma`（`Key::Command(',')` + `Mods { cmd: true, shift: true, .. }`）→ `SettingsOpen`；`mod+shift+e/g/b/x/backtick` → `ViewFiles/ViewChanges/ViewBrowser/ViewPlugins/ViewTerminal`；`mod+shift+plus`/`mod+-`/`mod+0` → `ZoomIn/Out/Reset`；`mod+n`/`mod+o` → `WorkspaceNew/Open`。
  - `command_for` 在 `Mods::NONE` 的普通字符（如 `Key::Text("e")`）返回 `None`，不误吞输入。
  - `display_shortcut` 返回 `Ctrl+Shift+E`（非 Mac）等展示文本。
- [ ] **Step 2: 运行测试确认 RED**。
- [ ] **Step 3: 实现 `commands.rs`** — 对齐 `frontend/src/app/commands/defaultCommands.ts` 的默认键位；`on_key_capture` 接线到 `lib.rs`（文本输入优先：仅在匹配快捷键时返回 true）。
- [ ] **Step 4: 运行测试 GREEN**。
- [ ] **Step 5: 提交** — `feat(rune): add command keymap for shell shortcuts`。

### Task 4: 壳状态机

- [ ] **Step 1: 写失败测试** — `shell::tests`：
  - 初始状态有 1 个 `Launcher` 中心标签且激活；`open_center(Terminal)` 新增并激活终端标签，`open_center(Terminal)` 再次调用复用已有终端标签。
  - `open_tool(Files)` 展开右侧面板并切换 `active_tool`；`toggle_right()` 折叠但不改变 `active_tool`；`toggle_both()` 在两侧都折叠时同时展开，否则同时折叠。
  - `close_center` 关闭活动终端标签后回退到 Launcher（Launcher 不可关闭）；缺省 `active_tool = Files`。
  - `push_toast` 递增 `toast_seq` 并可 `dismiss_toast`；`open_settings_group("environment")` 打开 Settings 工具并切组。
- [ ] **Step 2: 运行测试确认 RED**。
- [ ] **Step 3: 实现 `shell.rs`** — 纯状态与转换；不依赖 Rune 渲染。
- [ ] **Step 4: 运行测试 GREEN**。
- [ ] **Step 5: 提交** — `feat(rune): add shell state for panels, tools and center tabs`。

### Task 5: Adlo 壳布局与公共组件

- [ ] **Step 1: 写失败测试**（Rune 无头/Rust 视图测试）— `shell_scene_tree_contains_regions`：用 `scene_shell_ready` 视图渲染/构建，断言包含 key `titlebar`、`shell-menu-button`、`center-tab-strip`、`leftbar`、`center-pane`、`rightpanel`、`tool-files`、`tool-settings`、`titlebar-toggle-left`、`titlebar-toggle-right`、`titlebar-toggle-both`、`settings-nav`（12 组）、`toast-region`；且无 `nav-wizard` 旧顶栏。
- [ ] **Step 2: 运行测试确认 RED**。
- [ ] **Step 3: 实现 `components.rs` 与壳视图**（`lib.rs`）：
  - 标题栏高 36：汉堡菜单按钮 + 中心标签条（Launcher/终端/浏览器，标签点击切换/关闭）+ 拖拽车道（`.window_drag()`）+ 添加工作区 + 面板三按钮；窗口控件使用 Rune 原生标题栏（`App::titlebar(Titlebar::new(36.0))`）或自绘最小控件。
  - 汉堡菜单：overlay（`.anchored`/absolute）含 File/View/Help 三组项，动作走 `commands`/`shell`；未迁移项以 `push_toast` 提示「待迁移」。
  - 左栏：宽 260 / 折叠 48；展示「剪贴板历史」「系统监控」两个占位块（key `leftbar-clipboard`、`leftbar-sysmon`）。
  - 中心区：Launcher 入口页（`centerLauncherOpenBrowser`、`centerLauncherOpenTerminal`、`centerLauncherOpenDsh` 占位 toast）+ 终端/浏览器视图。
  - 右侧面板：工具切换条（6 工具）+ 内容（Files=`files_view`、Changes=`changes_view`、Browser=`browser_view`、Terminal=`terminal_view`、Plugins 占位、Settings=`settings_view` 带 12 组导航，仅 environment 有内容其余占位）。
  - 既有 `wizard_view` 成为壳上 overlay（`show_wizard`）；`screen` 旧路由迁移为 shell 状态；保留 key `nav-*` 仅在有既有外部断言时（当前无）不保留。
  - 主题接入：所有视图用 `theme::Theme`；`tok::accent` 替换为 `theme.accent`。
  - i18n 接入：新壳文案用 `i18n::t_lang(state.lang, key)`；旧视图保留 `text()` 兼容层但 shell/menu/settings nav 全部 key 化。
- [ ] **Step 4: 运行测试 GREEN**。
- [ ] **Step 5: 提交** — `feat(rune): replace top-nav skeleton with Adlo shell layout`。

### Task 6: 场景、联调与收口

- [ ] **Step 1: 更新场景与 README** — `ready` 显示壳 + 设置(environment)，`workspace` 显示壳 + Files，`terminal`/`browser` 切中心标签并启动客户端，`wizard` 显示向导 overlay；新增 `shell` 场景（默认 Launcher + Files 工具）；README 记录新场景与 `gen-rune-i18n.mjs`。
- [ ] **Step 2: 无头验证** — 运行 `cargo run -p adlo-rune -- --scene shell --tree <tmp>`（或已构建 exe）断言关键 key；`--snap` 出图；真实 `adl-server` 下运行 `ready/workspace/terminal/browser` 场景及脚本点击 `titlebar-toggle-left`、`tool-settings`、`settings-group-browser`（占位）；
- [ ] **Step 3: 门禁** — `cargo test -p adlo-rune --lib`、`cargo clippy -p adlo-rune --all-targets -- -D warnings`、`cargo fmt --all -- --check`、`cargo check -p adlo-rune --target wasm32-unknown-unknown`、`pnpm --dir adlo run check:fast`。
- [ ] **Step 4: 进度文件收口** — 记录测试输出与时间；用例/场景证据；待用户确认。
- [ ] **Step 5: 提交** — `docs(rune): record shell foundation slice`。
