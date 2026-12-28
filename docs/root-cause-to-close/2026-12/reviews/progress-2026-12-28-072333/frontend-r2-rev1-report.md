## 范围

- scope：frontend
- phase：r2
- rev：1
- 审查文件（9）：`localAuthPorts.ts`、`localAuthPorts.test.ts`、`dshVersionRuntime.ts`、`useFoldTooltipPosition.ts`、`useFoldTooltipState.ts`、`useFoldTooltipState.scroll.test.tsx`、`terminalRendererTypes.ts`、`terminalWebglRenderer.ts`、`terminalRenderer.test.ts`。
- 需求真源：`docs/root-cause-to-close/2026-12/progress-2026-12-28-072333.md` 事项 2、3、4、5。
- R2 清理核对：死代码 / 无效守卫 / 修复后多余防御 / 失效诊断日志 / 未消费导出与回调 / 清理链完整性。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- 无上一轮 finding（R1 rev3 结论为零，本轮按 R2 清理口径全量复核 9 个文件）。

## 新增发现

- 无。全量复核结论：
  - 事项 3（DSH）：`isDshAppPath` 仅排除 `/api` 与 `/api/...`，`routeLocalUrl` 仅在 `opener === 'dsh'` 时应用该判定；`isDshAppUrl` 有唯一生产消费者（`dshActions.ts` 的 `sameServiceOrigin`），`dshVersionRuntime.ts` 注释与过滤实现一致；`localAuthPorts.ts` 无残留旧注释，新增用例断言 `/api/relay/panel` 返回 null、`/chat/123` 仍为 dsh。
  - 事项 2、5（行号槽覆盖层）：`repositionOverlayOnScroll` 已移除且全仓零引用；`overlayCache` 仅由 `removeGutterHoverOverlay`/`ensureGutterHoverOverlay` 读写，`clearGutterHoverOverlays` 与 `updateGutterHoverOverlay(view, null)` 均被 `useFoldTooltipState.ts` 消费；`ensureGutterHoverOverlay` 的 `isConnected`/`parentElement` 检查因 `gutterHoverSync` 的 `mouseout` 会移除同名 overlay 而仍需保留（非多余防御）；滚动 rAF 节点复用与内容行 hover 用例与实现一致，无失效注释或调试日志。
  - 事项 4（彩色 emoji）：`hasColorEmojiCandidate` 由 `terminalWebglRenderer.ts` 与 `buildTextRuns` 消费，`emojiCandidate` 字段参与 run 合并判定（非只写字段）；`coloredTextured` / `cursorColorGlyph` 均有生产者与 `drawBatch(..., 2)` 消费者，`length > 0` 守卫与配套 `gl.bindTexture` 一致（`drawBatch` 空数组提前返回，守卫用于避免空批次前多余绑定，与既有 `cursorGlyphTextured` 守卫同构）；JSDoc 与实现逐句一致；无诊断日志残留。

## 记录不修

- 可选简化（非缺陷）：`clearGutterHoverOverlays(view)` 与 `updateGutterHoverOverlay(view, null)` 语义等价，均只移除本模块 `overlayCache` 节点；当前分别表达「卸载清理」与「指针离开槽位」两处语义，保留不构成行为或事实问题。
- 可选测试补充（沿用 R1 rev3）：`useFoldTooltipState.scroll.test.tsx` 仍未覆盖「滚动时隐藏已显示的折叠 tooltip」（`handleScroll` 的 `tooltipVisibleRef` 分支）。
- 已知边界（沿用 R1 rev2/rev3）：`rasterizeRun` 以白色栅格化，纯白/近白（各通道 ≥ 245）的等通道 emoji 像素与白色文本字形在像素上不可区分，仍按非彩色 tile 走前景色 alpha 着色。

## 结论

- 需修复项：0
- critical/high/medium/low：各 0 / 0 / 0 / 0。
