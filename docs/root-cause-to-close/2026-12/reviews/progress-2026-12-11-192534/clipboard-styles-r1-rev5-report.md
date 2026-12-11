## 范围

- scope：clipboard-styles
- phase：r1
- rev：5
- 快照：`.review-diffs/`（manifest r1 rev5，base `4cd67b992`，只看 rev5 快照）
- 文件（3）：
  - `adlo/frontend/src/styles/regions/leftbar-clipboard.css`
  - `adlo/frontend/src/styles/regions/rightpanel/markdown-preview.css`
  - `adlo/frontend/src/styles/clipboard-viewer-image.test.ts`
- 本轮 rev5 相对 rev4 的实际差异仅一处：`leftbar-clipboard.css:761-763` 的媒体块注释改写（rev4 `index 9dae79ac5` → rev5 `ad46605b3`，+55 B）；`markdown-preview.css` 与测试文件内容与 rev4 相同。
- 只读审查：未改源码/配置，未跑 git，未跑 vitest / check:review；未启动 dev server / 浏览器，无端口占用（仅用 System.Drawing 在 `%TEMP%` 生成截图裁剪副本）。
- 上下文：`adlo/frontend/src/styles/regions/leftbar-clipboard.css:690-783`、`adlo/frontend/src/styles/testing/cssRules.ts`、`adlo/frontend/src/app/features/clipboard-history/{ClipboardItemViewer.tsx,useImageZoomPan.ts}`、`%TEMP%\opencode\touch-media-probe.mjs`、`%TEMP%\opencode\real3-touch-nav.png`、进度文件 P3/P4 段。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- **F1（low/文档，媒体块注释与容器 `pointer-events: none` 矛盾）已关闭**。
  - 现注释 `leftbar-clipboard.css:761`：「触屏没有 hover：按钮常驻可见、可点（容器本身仍不接指针，滚轮/拖拽落到图片面）」。
  - 与实现逐句对照：容器 `.adl-clipboard-viewer__image-nav` 在 `:700-701` 恒为 `pointer-events: none`，媒体块 `:764-772` 只覆盖容器 `opacity: 1` 与按钮 `pointer-events: auto`；`:disabled`（`:755-759`，特异度 0,2,0）仍压住媒体块按钮规则（0,1,0），禁用端点仍不接指针。注释不再声称容器可点，原矛盾消除；「滚轮/拖拽落到图片面」与 `useImageZoomPan.ts:242` 把非 passive `wheel` 监听挂在 stage 上一致。
  - 次要建议「补一句 `(pointer: coarse)` 也可能带 hover」未采纳，但注释不再作排他性断言，属措辞完整度而非事实错误 → 转「记录不修」。
- **F2（low/正确性，触屏分支仅有文本断言）已关闭**。
  - 复读取证脚本 `%TEMP%\opencode\touch-media-probe.mjs:23-52`：对真实 WebView2（CDP `http://127.0.0.1:9334`、页面 `http://127.0.0.1:5174`）先读桌面态，再 `Emulation.setTouchEmulationEnabled { enabled: true, maxTouchPoints: 5 }` 后复读，输出含 `matchMedia('(hover: none)')` / `matchMedia('(pointer: coarse)')` 与 `getComputedStyle(nav/按钮)`，并在触屏态截图；进度文件 `docs/root-cause-to-close/2026-12/progress-2026-12-11-192534.md:95` 原样记录「桌面 `hover:none=false` → nav `opacity 0 / pointer-events none`；触屏 `hover:none=true, pointer:coarse=true` → nav `opacity 1`、可用按钮 `pointer-events auto`、禁用按钮仍 `none`」。
  - 物证核对：`%TEMP%\opencode\real3-touch-nav.png`（22:20:31，58 KB，暗色主题）存在；放大裁剪后可见图片区左右边缘各有常驻圆形前后按钮（无悬停），与 `opacity 1` 一致；probe 直接打印 `matchMedia` 结果，能证明媒体特性确实翻转，不是只改了触摸事件。§5.7「CSS 改动须有真实 WebView 计算样式证据（至少当前主题）」已满足。
  - 说明：该证据为手工取证而非自动化断言，F2 请求的正是此项；文本用例仍保留为级联顺序守卫（`clipboard-viewer-image.test.ts:91-98`）。

## 新增发现

- 无。rev5 唯一改动为注释改写，未改选择器/声明；媒体块、`markdown-preview.css` 的 `will-change` 段与测试文件均与 rev4 逐字相同，未引入新回归或契约错误。

## 记录不修

- `leftbar-clipboard.css:761` 仍只写「触屏没有 hover」，未说明 `(pointer: coarse)` 也可能出现在带 hover 的设备上；注释未作排他性断言，属措辞完整度，可选补一句「无 hover 或粗指针设备都命中」。
- `clipboard-viewer-image.test.ts:89` 的 `baseline` 锚 `:755` 的 `:disabled` 规则而非按钮基线（`:711`）：必要条件加强版，纯健壮性；锚到 `listRuleGroups` 下标更稳。
- `clipboard-viewer-image.test.ts:97` 的 `slice(media)` 只证明「媒体块之后某处有 `pointer-events: auto`」，将来尾部出现别的 `auto` 会削弱守卫；建议改为取媒体块内按钮规则体。
- 焦点环 `leftbar-clipboard.css:749-752` 用 `var(--accent)`：`tokens.md` 允许作焦点环，可选换 `--focus-ring` 系 token 获得 `prefers-contrast: more` 增强。
- `leftbar-clipboard.css:711-726` 与 `markdown-preview.css:172-193` 的浮层外皮（`color-mix … 82%` + `backdrop-filter: blur(6px)` + 细边框 + `--radius-full`）逐字重复：Fowler「Duplicated Code」，可选抽公共类/token。
- `clipboard-viewer-image.test.ts:69-83` 的过滤前缀只含 `:hover` 链，`focus-within` 半边（`:729`）无该用例断言；后续 `:110-122` 的新用例已覆盖，删 `focus-within` 半边仍缺针对性红色，影响限于键盘路径。
- 跨 scope（owner：clipboard-viewer）：`ClipboardItemViewer.tsx:982` 注释仍写「悬停图片主内容区才显现」，未提键盘聚焦与触屏常驻；CSS 侧 `:690` 已更新，由该 scope 决定是否同步。
- `clipboard-viewer-image.test.ts:46` 标题括号承诺「images open at their own pixels」由 `ClipboardItemViewer` 用例承担，本用例只锁面板尺寸与无 `--panel--image` 变体；纯措辞。
- 触屏行为证据仍是主代理手工取证（`touch-media-probe.mjs`），未沉淀为可重复脚本进仓；`cdp-eval.mjs` 未暴露媒体特性模拟，后续同类 CSS 验证仍需临时脚本。

## 结论

- 需修复项：0
- critical/high/medium/low：0 / 0 / 0 / 0
