# 图片放大发糊：`will-change: transform` 的栅格拉伸与 fit 基准叠加（2026-12-11）

## 症状

剪贴板「放大查看」里打开截图，放大到 200%–400% 后文字明显发虚，用户描述「很糊、和截图时不一样」；缩略图与后端原图都正常。

## 根因（两层叠加）

1. **合成层栅格拉伸**：图片 stage 带常驻 `will-change: transform`，靠 `transform: scale()` 缩放。Chromium 的 GPU 合成路径会按**布局尺寸**栅格化该图层，缩放时只拉伸这张低分辨率位图。
   - 实测（同一张 928×992 图、同一取景区域截图、相邻像素梯度均值）：`will-change` + `scale(2)` = **4.07**；去掉 `will-change` 的 `scale(2)` = **6.10**。
   - 首次用 **headless** Chrome 复现时两者无差异（软件栅格路径），导致误判「transform 没问题」；改用 headful / 真实 WebView2 才复现。
2. **基准口径叠加**：当时「100% = 适应窗口」，793×969 截图 fit ≈ 55%，真正 1:1 在 183%，400% 已是 2.19× 原生；3840×2160 截图 fit ≈ 18%，400% 也只有 0.72× 原生，**永远看不到实际像素**。用户既不知道哪一档是 1:1，也无从判断当前是原生像素还是插值放大。

## 修复

- 图片按「原生像素 × 缩放」写**布局宽高**（`width/height` + `max-width/max-height: none`），缩放时不改 `transform: scale`；内层 stage 只做 `translate` 平移。
- 缩放口径改为 **100% = 实际像素**；打开/切换条目默认 100%；「适应窗口」按视区等比缩小（fit 上限 100%，小图不放大；fit < 25% 的超大图把下限放宽到 fit）。
- `will-change: transform` 只在拖拽期间启用（`.is-dragging`）；拖拽只改平移，不换分辨率。
- 同类根因一并修中心媒体预览的 `.adl-media-zoom__stage`（仍保留 fit 基准）。

## 验证方式（可复用）

- 真实 WebView2 + CDP：读 `getComputedStyle(stageInner).willChange`（应为 `auto`）、图片 `style.width/height` 与 `naturalWidth/Height` 相等（100% 时）、面板尺寸。
- 触屏媒体特性：`Emulation.setTouchEmulationEnabled` 会翻转 `(hover: none)/(pointer: coarse)`；`Emulation.setEmulatedMedia` 的 `features` 对 hover/pointer **不生效**（实测），不要用它取证。
- 删除性推演：把 `will-change` 常驻回去 → 样式守卫用例变红；把默认缩放改回 fit → 缩放用例变红。

## 教训

- 只看 CSS 文本或 headless 截图不足以判断「锐度」；要读计算样式并用真实 GPU 合成路径截图。
- 同特异度的触屏常驻规则必须排在基线 `pointer-events: none` 之后，否则「看得见却点不动」；`:disabled`（0,2,0）会被 `:hover` 后代选择器（0,3,0）盖掉，启用规则要显式 `:not(:disabled)`。
- 口径变更会推翻旧 ADR：见 [ADR 0050](../../adr/0050-clipboard-viewer-actual-pixel-baseline.md) 与 [ADR 0041](../../adr/0041-image-zoom-baseline-is-fit-to-window.md) 的部分取代关系。
