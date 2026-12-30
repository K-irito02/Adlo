# Responsive Design

> 实现说明：文中旧 CSS 文件路径来自已删除的 React 前端；响应式原则仍适用，当前实现以 Rune 壳 `theme.rs` 布局常量与各视图布局代码为准。

Current implementation: `adlo/rune-app/src/theme.rs` layout constants（`TITLEBAR_HEIGHT`、`SIDEBAR_WIDTH`、`RIGHT_PANEL_MIN` 等）与 `rune-app/src/*_ui.rs` 的窄档布局处理。

The desktop renderer is a single window app; it is therefore tuned for **resizable desktop windows** rather than full mobile layouts, but it remains usable down to 640 px wide (minimum supported).

## Breakpoints（现行，以源码为准）

| Breakpoint | Effect |
| --- | --- |
| ≤ 960 px | statusbar 相关适配 |
| ≤ 640 px | 最小宽度：`form-layout` 等单列回退，保证可读 |

## Touch & hover

The renderer uses `:hover` for affordances but never relies on it for required interactions, so it remains usable on touch hardware where pointer hover does not exist.

## Testing matrix

| Width | Manual smoke check |
| --- | --- |
| 960 px | statusbar 适配生效 |
| 640 px | Minimum supported — form 等单列回退，内容可读 |
