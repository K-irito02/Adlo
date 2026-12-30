# Themes

Source of truth: `adlo/rune-app/src/theme.rs`（`ThemeMode` / `Theme` 语义 token 与布局常量）。历史 React/CSS 实现（`frontend/src/styles/themes.css`、`theme.ts`）已随全面 Rune 迁移删除；本页只保留当前主题语义与设计约束。

The desktop renderer ships **2 appearance modes (light / dark)** plus `system` mode, resolved in the Rune shell via `ThemeMode::resolve(system_dark)`.

## Token contract

Rune 壳的每个视图从 `Theme` 读取语义 token（如 `bg` / `bg_secondary` / `bg_elevated` / `bg_muted`、`text_primary` / `text_secondary` / `text_muted` / `text_disabled` / `text_on_accent`、`border_subtle` / `border_default` / `border_strong`、`accent` / `accent_hover` / `accent_active` / `accent_soft` / `accent_contrast` / `accent_violet` / `accent_orange`、`info` / `success` / `warning` / `danger` 及其 soft 值、`focus_ring`、阴影/圆角等），保持 theme-agnostic：

| Category | Semantic values |
| --- | --- |
| Background | `bg`, `bg_strong`, `bg_elevated`, `bg_muted`, `bg_overlay`, `bg_input`, `bg_input_translucent`, `bg_card` |
| Surface | `surface`, `surface_elevated`, `surface_raised`, `surface_sunken`, `surface_hover`, `surface_active` |
| Text | `text_primary`, `text_secondary`, `text_muted`, `text_disabled`, `text_inverse`, `text_on_accent` |
| Border | `border_subtle`, `border_default`, `border_strong` |
| Seam hairline | 中区↔右侧面板 3px 静态发丝线默认色（亮/暗两套极光渐变 `accent` → `accent_violet` → `accent_orange`；用户 2026-12-21 原型选定 E 方案；悬停/拖拽提示色仍用中性 `text_secondary`） |
| Accent | `accent`, `accent_hover`, `accent_active`, `accent_soft`, `accent_contrast`, `accent_violet`, `accent_orange` |
| Status | `info` / `info_soft`, `success` / `success_soft`, `warning` / `warning_soft`, `danger` / `danger_soft` |
| Misc | `focus_ring`, 阴影、圆角、间距与布局常量 |

## Shell background baseline

- The renderer shell prefers a mostly uniform structural background to reduce panel fragmentation and visual noise.
- Light mode uses `rgb(248, 248, 248)` as the primary shell canvas; dark mode uses `rgb(20, 20, 20)`.
- Structural containers such as the title bar, left rail, center shell header, right tool rail, tool panes, and status bar should prefer `bg` unless a stronger separation is necessary.
- Raised controls and overlays such as inputs, composer shells, dropdowns, menus, and popovers may use `bg_input`, `surface_elevated`, or `surface_raised` to preserve interaction clarity.

## Embedded editor/preview surfaces

- Editor/preview/media views resolve against the same shell background baseline; they must not introduce a second visual system.
- Change-preview diff colors are semantic tokens (line-level insert/remove backgrounds and gutter distinction); character-level changes use an accent/stripe distinct from line-level fill.
- Markdown preview may use GitHub-style palettes as a separate preview axis, but must switch with the resolved app theme and preserve typography/contrast.
- Third-party embedded surfaces (CEF webpage frames, rendered PDF/media) follow their own palettes; the shell only draws their frame according to `Theme`.

## Mode resolution

```rust
pub enum ThemeMode { System, Light, Dark }

impl ThemeMode {
    pub fn resolve(self, system_dark: bool) -> bool { /* system → system_dark */ }
}
```

- `themeMode` and `language` are backend-authoritative (`/app/preferences`), loaded at startup via `/app/info`; Rune `State` applies them without a DOM pre-paint script.
- When `themeMode == System`, the shell follows the OS appearance and re-resolves `Theme` without requiring a backend round-trip.
- `ADLO_THEME` / `ADLO_UI_LANG` provide startup-only environment overrides for development/testing; persisted preferences remain `/app/preferences`.

## Contrast targets

Each theme is tuned to meet:

- **WCAG AA** for body text on `bg` (≥ 4.5:1).
- **WCAG AA** for icons + small UI text on `surface` (≥ 4.5:1).
- **WCAG AA** for `text_on_accent` over `accent` (≥ 4.5:1).
- Non-text indicators (handles, focus rings, dividers) ≥ 3:1 against adjacent colors.

When the system requests increased contrast, borders and focus rings should remain clearly visible (no color-only reduction of state).

## Testing

- `cargo test -p adlo-rune --lib` covers `ThemeMode` resolution and token/contrast/layout assertions where present.
- `adlo-rune --scene ready --snap <png> --settle` and `e2e:rune` cover headless rendering structure; real-window visual acceptance remains with the user.
