# Design System

> 定位：本目录为 Adlo 桌面渲染器的设计规范与实现契约（中英双语：canonical design-system reference + implementation contract）。
> 当前实现为 Rune 壳：token 真源 `adlo/rune-app/src/theme.rs`，公共组件 `adlo/rune-app/src/components.rs`，各域视图在 `adlo/rune-app/src/*_ui.rs`。旧的 React/CSS 前端实现已随全面 Rune 迁移（ADR 0071/0074）删除，本文档中历史路径/选择器示例仅作设计参考。

This is the canonical design-system reference for the **Adlo** desktop renderer. Current implementation lives in `adlo/rune-app/src/`; legacy React/CSS paths quoted in pattern pages are historical context only.

## Goals

- **Standardised, structured UI** for the complete product form (desktop host + third-party harness integration).
- **Two theme modes** (`light`, `dark`) + `system` resolution, with consistent semantic tokens.
- **WCAG AA** color contrast, full keyboard accessibility, screen-reader friendly labels.
- **Responsive** down to a 640 px window (minimum supported width).
- **Performance-first**: bounded lists, debounced inputs, no synchronous layout thrash or blocking work on the render thread.
- **Test coverage** for state/theme/i18n and headless scene structure (`cargo test -p adlo-rune --lib`, `e2e:rune`).

## Directory Structure

> **Pattern quick reference**: the per-pattern checklist lives in
> [`.agents/rules/ui-patterns.md`](../../.agents/rules/ui-patterns.md) (on-demand, not injected every session).

```
docs/design-system/
├── README.md                # This file — overview & index
├── action-flash-triad.md    # Action flash triad pattern
├── allowlist-manage-dropdown.md  # Allowlist manage dropdown pattern
├── button-loading-overlay.md     # Button loading overlay pattern
├── drag-drop-feedback.md         # Drag drop feedback & lifted copy pattern
├── browser-landing-surfaces.md   # 着陆页卡片表面 + 视频音量控件
├── foundations/             # Core design primitives
│   ├── README.md
│   ├── tokens.md            # Design tokens (spacing/typography/radius/shadow/...)
│   └── themes.md            # light/dark modes, system resolution, ThemeMode
├── components/
│   ├── README.md
│   └── components.md        # UI component specs (Button/Card/Pill/Modal/Toast/...)
└── guidelines/              # Quality & usage practices
    ├── README.md
    ├── accessibility.md     # WCAG AA, keyboard nav, screen reader, contrast
    ├── responsive.md        # Breakpoints, app-shell adaptation
    ├── testing.md           # Unit/headless/Rust coverage strategy
    └── data-visualization.md # Dynamic heatmap levels + branch categorical palette
```

## Layered Architecture

```
adlo/rune-app/src/
├── main.rs / lib.rs         # 进程入口；State 真源、壳根视图与无头场景入口
├── shell.rs                 # 壳布局状态（标题栏/左右面板/中心标签/工具切换/设置组）
├── components.rs            # 公共组件与内联 SVG 图标常量
├── theme.rs                 # 亮/暗语义 token、ThemeMode 与布局常量
├── i18n.rs / i18n_catalog.rs / i18n/catalog.json  # 中英词表与运行时翻译
├── commands.rs              # 快捷键/命令注册表与键位
├── settings_ui.rs           # 设置全集、搜索与环境/存储/浏览器/终端组
├── workspace.rs / workspace_ui.rs / editor.rs / editor_ui.rs   # 文件、编辑器、预览、补丁
├── terminal.rs / terminal_ui.rs                               # 终端多标签/分屏渲染
├── browser.rs                                                 # CEF 本地 socket 浏览器面板
├── harness.rs / harness_ui.rs / periph.rs / periph_ui.rs      # DSH/OpenCode 与系统工具
└── git_vis.rs / git_vis_ui.rs / patch.rs / patch_ui.rs / update.rs / background_asset.rs
```

## Quick Start

Theme definition:

```rust
let theme = ThemeMode::Dark.resolve(system_dark); // light / dark / system
let tokens = Theme::for_mode(theme);               // 亮/暗语义 token（bg/text_*/accent/border_* 等）
```

> 设计模式页中的 `render*` / React 组件 / CSS 类名示例是历史前端的实现参考；当前 Rune 实现以 `theme.rs` token 与 `components.rs` 组件为准。

## Module Index

| Document | Category | Topic |
| --- | --- | --- |
| [`action-flash-triad.md`](./action-flash-triad.md) | Patterns | 行级异步操作三态回显（loading → success/error，约 1.4s 复位） |
| [`allowlist-manage-dropdown.md`](./allowlist-manage-dropdown.md) | Patterns | 白名单管理下拉（下拉 + 添加按钮固定布局） |
| [`button-loading-overlay.md`](./button-loading-overlay.md) | Patterns | 按钮加载占位覆盖（文案隐藏占位 + 居中覆盖层） |
| [`foundations/tokens.md`](./foundations/tokens.md) | Foundations | Spacing / typography / radius / shadow / z-index / motion tokens |
| [`foundations/themes.md`](./foundations/themes.md) | Foundations | light/dark modes + system resolution rules |
| [`components/components.md`](./components/components.md) | Components | Button / Input / Card / Pill / Banner / Modal / Tooltip / etc. |
| [`guidelines/accessibility.md`](./guidelines/accessibility.md) | Guidelines | Keyboard, screen reader, contrast, reduced motion |
| [`guidelines/responsive.md`](./guidelines/responsive.md) | Guidelines | Breakpoints, app-shell adaptations |
| [`guidelines/testing.md`](./guidelines/testing.md) | Guidelines | Unit + headless + Rust coverage strategy |
| [`guidelines/data-visualization.md`](./guidelines/data-visualization.md) | Guidelines | Dynamic heatmap levels + branch categorical palette |

> **UI 模式速查**：[`ui-patterns.md`](../../.agents/rules/ui-patterns.md) — 按场景（对话框、菜单、悬停、点击、颜色、Hint Card、按钮、文件树等 20 类）索引到本文档各章节，开发时快速定位。

## Non-Negotiables

1. Components **MUST** consume semantic `Theme` tokens; long-lived hardcoded colors are a hard error in code review. Third-party embedded surfaces may mirror documented semantic/background values in code, but must stay aligned with [`themes.md`](./foundations/themes.md).
2. Icons **MUST** ship as inline SVG that inherits `currentColor`. **No emojis** anywhere in the UI.
3. Shared glyph geometry (e.g. the chevron family) MUST remain internally consistent so expand/collapse toggles don't visually jump; icon constants live in `components.rs`.
4. Every interactive control exposes default / hover / focus / active / disabled / loading states with adequate contrast and a readable keyboard focus.
5. The Rune shell never mutates persisted theme state directly from a view; preferences go through `/app/preferences` and `State.theme_mode` / `State.lang`.
6. Reduced motion is honored (no non-essential animation; respect system settings).
7. The desktop minimum supported window width is **640 px**.

## 设置面板行律

设置视图由 `settings_ui.rs` 的组视图与共享组件构造；行间距与分隔线由内容布局容器负责，不依赖旧 CSS 的 `:first-child` / `:last-child` 收边。新增设置组时同步 `SETTINGS_GROUPS` / 搜索索引锚点与重置清单，确保行、组与搜索跳转一致。

行内控件的垂直对齐与窄档堆叠由共享行组件/容器统一处理；表格式设置行（如终端 WSL 发行版列表）使用共享列轨道对齐名称 / 徽章 / 开关列，不在单个面板复制另一套布局。
