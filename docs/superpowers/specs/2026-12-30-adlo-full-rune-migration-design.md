# Adlo 全面迁移为 Rune（2026-12-30）

> 状态：规格已定（2026-12-30 grilling 一轮拍板）；首个切片按计划实施。
> 关联 ADR：[0071](../adr/0071-rune-shell-and-immediate-webview2-removal.md)、[0072](../adr/0072-cef-osr-engine-and-adlo-release-chain.md)、[0073](../adr/0073-cef-as-env-base-dependency.md)、[0074](../adr/0074-full-rune-migration-parity-and-milestones.md)。
> 进度：`docs/root-cause-to-close/2026-12/progress-2026-12-30-012127.md`。
> 计划：`docs/superpowers/plans/2026-12-30-adlo-full-rune-migration.md`。
> 上一阶段规格：`docs/superpowers/specs/2026-12-29-adlo-rune-cef-migration-design.md`。

## 1. 背景与用户决定（不再重问）

上一阶段已完成桌面浏览器 CEF OSR 迁移、CEF 环境基础依赖与 Rune 壳骨架（`adlo/rune-app` 4,482 行 / 9 文件，5 个屏：首启向导、环境基础依赖设置、文件与变更、终端文本原型、单标签浏览器）。主桌面壳仍是 Tauri 2.x + React/Zustand（`adlo/frontend` 365,887 行 / 2,001 文件 / 约 700 测试文件；`adlo/src-tauri` 9,936 行）。

2026-12-30 grilling 拍板：

| 编号 | 决策 | 结论 |
| --- | --- | --- |
| M1 | 迁移范围 | 按 ADR 0071 全量迁移：最终移除 `adlo/src-tauri`、`adlo/frontend` 与 Tauri 依赖/打包链；保留 `adl-server` 与 Rust crates 业务后端，Rune UI 经本地 HTTP/WS 消费；过渡期保留 Tauri 壳直到 Rune 对等。 |
| M2 | 交付节奏 | 多会话、多里程碑；本会话先产出全面规格 + 分片计划，并落地第一个可运行纵切片。 |
| M3 | 视觉/交互基线 | 以现有 React UI 的视觉、交互与文案为 **1:1 对等基线**；保留设计 token/布局/行为，不借迁移重设计；确有多种视觉方案时再按技能先出原型让用户选。 |
| M4 | 顺序与首片 | `壳基座 → 工作区/文件 → 编辑器/差异/预览 → 终端 → 设置全集/Harness → 浏览器对等 → 周边功能 → 移除 Tauri/React`；首个切片 = 壳基座。 |
| M5 | Web 端 | 桌面 + Web 共用同一套 Rune 源码（wasm32 可编译），桌面功能对等为先，Web 端跟随并按 Rune wasm32 能力补齐/明确降级。 |
| M6 | 原生能力落点 | 能下沉 `adl-server` 的下沉（新增 HTTP/WS 路由）；纯窗口/系统壳能力由 Rune 原生承担；最终不保留任何 Tauri 依赖。 |
| M7 | React 冻结 | 迁移期冻结 React 新功能（只修阻断性 bug），新功能只进 Rune；旧 Vitest 测试随切片迁入 Rune 无头测试后再删除旧实现。 |

## 2. 目标

- 用 Rune 实现与现有 React 壳 1:1 对等的桌面 + Web 应用：壳布局、工作区/文件、编辑器/差异/预览、终端、设置全集、Harness、浏览器、周边功能与桌面原生能力。
- 删除 Tauri 2.x + React/Vite/TypeScript 壳及打包链，保留并复用 `adl-server`/Rust crates 业务能力；发布链迁移到 Rune 桌面打包（Windows x64 先行）与既有更新源。
- 每个切片可独立运行、可验收；桌面与 wasm32 同源编译；Rune 无头工具与 Rust 测试作为回归保护。

## 3. 非目标（本次迁移不做）

- 不重写 `adl-server`/Rust 业务后端领域逻辑；仅做 Rune 接入所需的最小路由/契约补充。
- 不迁移任何旧 WebView2 浏览器数据（上一阶段已决定）。
- 不扩平台范围（Windows x64 先行；结构预留）。
- 不在 Web 端运行 CEF；Web 端浏览器保持 iframe/受限降级。
- 不借迁移重设计 UI/UX（M3）；不新增 React 功能（M7）。

## 4. 架构

### 4.1 Rune 壳模块边界（`adlo/rune-app/src/`）

| 模块 | 职责 | 首个切片 |
| --- | --- | --- |
| `theme.rs` | Adlo 设计 token（亮/暗，对应 `frontend/src/styles/{tokens,themes}.css`）、`ThemeMode::{System,Light,Dark}` 解析、布局尺寸常量 | 是 |
| `i18n.rs` + `i18n_catalog.rs` | 全量 zh-CN/en-US 词典（从 `frontend/src/app/i18n/{zh-CN,en-US}` 生成，键与文案同源）；`t(key)` / `t_lang(lang,key)`；保留旧 `tr` 兼容层供已迁移屏使用 | 是 |
| `commands.rs` | 命令/快捷键注册表（对齐 `frontend/src/app/commands/defaultCommands.ts`），`KeyEvent` → 命令分派 | 是 |
| `shell.rs` | 壳状态：左右面板折叠、工具切换、中心标签（Launcher/Terminal/Browser）、汉堡菜单、toast/通知；纯状态机与渲染辅助 | 是 |
| `components.rs` | 公共组件：按钮/图标按钮、卡片、toast 区、modal 壳、菜单项、工具切换条 | 是 |
| `workspace.rs`（扩展） | 工作区/文件树/变更树/多工作区/搜索/大纲/文件操作 | 否（后续切片） |
| `editor.rs` / `diff.rs` / `preview.rs` | 编辑器（TextEdit/高亮/折叠/查找/保存管线）、差异与补丁审查、Markdown/PDF/Office/媒体预览 | 否 |
| `terminal.rs`（扩展） | 自建终端渲染器、多标签/分屏/菜单/搜索/壳/WSL/会话恢复、wasm 降级 | 否 |
| `settings.rs` / `harness.rs` | 12 组设置、环境全集、Harness 版本管理 | 否 |
| `browser.rs`（扩展） | 浏览器全能力对等（标签池、Profile、下载 UI、书签目录、站点元数据、agent 规则、DevTools/清理、插件注入、CDP 控面） | 否 |
| `native.rs` / 后端路由 | 更新器、默认浏览器、媒体会话、文件对话框、拖放、单实例、后台素材、插件资产、端口扫描 | 否 |

现有 `lib.rs` 作为视图与状态编排入口；新代码保持单文件 ≤800 非测试行（Rune 约定）并拆模块。

### 4.2 数据与状态

- 后端信息经 `adl-server` 本地 HTTP/WS；Rune 原生承担窗口/菜单/托盘/对话框/快捷键等。
- 前端 Zustand slices 的状态字段在切片迁移时逐一映射到 Rune `State` 的强类型子结构；偏好/持久化经 `adl-server` 既有 `/app/preferences` 等接口，不新建平行存储。
- 异步操作继续用 `Latest<T>`/`task::spawn`/`poll` + 代际守卫，不在视图里做文件 I/O。

### 4.3 视觉与 i18n 同源

- 颜色/尺寸 token 逐值对照 `tokens.css` + `themes.css`（亮/暗），落在 `theme.rs` 并由测试锁定关键值。
- i18n 词典由 `adlo/scripts/gen-rune-i18n.mjs` 从 React i18n TS 文件生成 `i18n_catalog.rs`（`--check` 可校验漂移）；迁移完成前两边的 key 同源，新增 key 必须同步。生成的 catalog 有 `keys` 一致与抽样值测试。
- 新 Rune 文案一律用 key 查词典；动态数据用 `raw_text` + 显式拼接，不整串交给翻译。

### 4.4 测试接缝

- **Rune 无头工具**：`--scene <name> --tree/--snap/--script` 验证视图结构、关键 key、文本与交互（例如 `tap shell-toggle-left`、`tap tool-files`）。
- **Rust 单测**：状态机（`shell.rs`/`commands.rs`/`theme.rs`/`i18n.rs`）、解析器、渲染辅助纯函数。
- **真实 adl-server 联调**：每个涉及 HTTP/WS 的切片用真实服务验证请求/响应与错误路径。
- **wasm32**：`cargo check -p adlo-rune --target wasm32-unknown-unknown` 保持通过。
- **旧 React 行为与测试**：作为对等验收基线；新切片验收后删除对应旧实现与旧测试只在最终移除切片执行（M7）。
- 测试期望值来自规格 / 现有测试 / 实算样例（颜色取自 CSS 原值、文案取自词典原值）。

## 5. 切片与验收

1. **Slice 0（本规格/计划/ADR/进度/术语）**：已定稿。
2. **Slice 1 壳基座**：`theme.rs`、全量 i18n catalog、`shell.rs` + `components.rs` + `commands.rs`、Adlo 壳布局（标题栏/汉堡菜单/中心标签条/左侧栏/中心区/右侧工具面板）、12 组设置导航壳、toast/dialog 基座、快捷键分派、无头场景与测试；wasm32 检查通过。
3. **Slice 2 工作区与文件**：工作区打开/添加/列表、懒加载文件树、变更树、文件操作、搜索分页窗口、大纲、多工作区、HTTP/WS 刷新。
4. **Slice 3 编辑器/差异/预览**：CodeMirror 6 对等的文本编辑/高亮/折叠/查找/保存管线、inline/side-by-side diff、补丁审查、Markdown/PDF/Office/媒体预览。
5. **Slice 4 终端**：自建渲染器与完整终端交互、多标签/分屏/菜单/WSL/壳选择、wasm 降级。
6. **Slice 5 设置全集 + Harness**：12 组设置逐组对等；DSH/OpenCode 版本管理/来源/运行态/端口冲突/认证。
7. **Slice 6 浏览器对等**：CEF 协议与浏览器 UI 对等清单逐项验收（中心/面板池、Profile/UDF、下载、书签目录/导入导出、历史、站点元数据、agent 规则、默认浏览器、媒体、菜单/DevTools/清理、插件注入、CDP 控面）。
8. **Slice 7 周边功能**：Git 可视化、剪贴板历史、系统监控、关于/更新、插件面板。
9. **Slice 8 移除 Tauri/React**：桌面原生能力下沉/原生化完成；删除 `adlo/frontend`、`adlo/src-tauri` 与 Tauri 依赖/补丁；迁移构建/发布（NSIS、latest.json）/开发启动器/门禁/E2E/通知/文档；`check:changed` 等门禁切到 Rune。

**全局验收**：每片 `cargo test -p adlo-rune --lib`、`cargo clippy -p adlo-rune --all-targets -- -D warnings`、wasm32 check、相关无头场景/真实服务联调、`pnpm --dir adlo run check:fast`；候选收口跑完整 `check:changed`；按 `root-cause-to-close` P3→P4（R1/R2 零问题）→P5→P6；不 push。

## 6. 风险与责任

- **规模**（365k 行/700 测试文件）：严格按切片推进，每片可运行验收；不一次性翻译。
- **Rune 预发布**：钉 `dev` rev `5696bba4`；升级/fork 由 Adlo 自担；单线程帧、无帧内文件 I/O、文件大小约束。
- **缺失组件**：代码编辑器、PDF/Office 预览、图表等需在 Rune 原生实现或复用 Rune 能力，切片 3/7 预估重。
- **Web wasm32**：字体/输入/终端/浏览器能力有限，按 M5 明确降级。
- **双栈过渡**：Tauri 壳与 Rune 壳并存期间冻结 React 新功能，避免继续分叉；旧测试作为对等验收基线，最终删除。
- **发布链**：Rune 桌面打包/签名/更新需在 Slice 8 前完成验证；不破坏既有更新源与签名约束。
