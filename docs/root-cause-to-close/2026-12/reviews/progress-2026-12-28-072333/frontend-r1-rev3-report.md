## 范围

- scope：frontend
- phase：r1
- rev：3
- 审查文件（9）：`localAuthPorts.ts`、`localAuthPorts.test.ts`、`dshVersionRuntime.ts`、`useFoldTooltipPosition.ts`、`useFoldTooltipState.ts`、`useFoldTooltipState.scroll.test.tsx`、`terminalRendererTypes.ts`、`terminalWebglRenderer.ts`、`terminalRenderer.test.ts`。
- 需求真源：`docs/root-cause-to-close/2026-12/progress-2026-12-28-072333.md` 事项 2、3、4、5。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1（low，`pushInvertedCursorGlyph` JSDoc 与彩色 emoji 光标分支不符）——**已关闭**。`terminalWebglRenderer.ts` 842-846 行 JSDoc 已改为：普通字形按该格背景色走 mode=1（alpha 乘 vColor）；彩色 emoji tile 推入 `colorSink`，以 mode=2 白色顶点色保留 RGB 并乘 faint alpha。与 877-882 行实现（`tile.color` 时 `pushQuad(colorSink, ..., [1,1,1,alpha])`，否则 `rgba(style.bg, alpha)` 走 `sink`）、835-838 行 `drawBatch(cursorColorGlyph, 2)` 及 265-269 行着色器语义逐句一致。

## 新增发现

- 无。全量复核 rev3 快照中 frontend 9 个文件：
  - 事项 3：`routeLocalUrl` / `isDshAppPath` / `isDshAppUrl` 的注释、返回 null 语义与用例一致；`dshVersionRuntime.ts` 关闭注释与 `sameServiceOrigin` 同源且双方 `isDshAppUrl` 的过滤一致。
  - 事项 2、5：`useFoldTooltipPosition.ts` 仅移除/更新自身 `overlayCache` 节点，`clearGutterHoverOverlays` 不删除 `.cm-gutters` 内其它 overlay；`useFoldTooltipState.ts` 滚动 rAF 原节点重定位并隐藏 tooltip；滚动用例与内容行 hover 用例与实现及进度描述一致。
  - 事项 4：`hasColorEmojiCandidate`、`buildTextRuns` 的 emoji 拆分 JSDoc、`rasterizeRun` 等通道黑/灰判据、`coloredTextured` mode=2 批次、彩色光标批次及新增用例断言一致。
  - 未发现本轮修复引入的回归或新的契约/注释漂移。

## 记录不修

- 已知边界（沿用 rev2）：`rasterizeRun` 以白色栅格化，纯白/近白（各通道 ≥ 245）的等通道 emoji 像素仍按非彩色 tile 处理。
- 审查备注（沿用 rev2）：`tests-ack-r1-rev3.md` 仍未自动收录 `terminalRenderer.test.ts` 新增的两条 `it.each` 等通道 emoji 用例（快照只枚举 `it`/`test` 直接调用）；已按删除性推演核对有效性，非代码 finding。
- 可选测试补充（沿用 rev2）：`useFoldTooltipState.scroll.test.tsx` 未覆盖「滚动时隐藏已显示的折叠 tooltip」（`handleScroll` 的 `tooltipVisibleRef` 分支）。

## 结论

- 需修复项：0
- critical/high/medium/low：各 0 / 0 / 0 / 0
