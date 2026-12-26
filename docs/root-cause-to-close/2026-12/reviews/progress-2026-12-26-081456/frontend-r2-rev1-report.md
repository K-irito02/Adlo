## 范围

- scope：frontend
- phase：r2
- rev：1
- 审查文件（归属本 scope 的 8 个文件）：
  - `adlo/frontend/src/app/components/terminal/TerminalView.tsx`
  - `adlo/frontend/src/app/components/terminal/__tests__/TerminalView.test.tsx`
  - `adlo/frontend/src/app/features/center/CenterTerminalView.tsx`
  - `adlo/frontend/src/app/features/center/__tests__/CenterTerminalView.test.tsx`
  - `adlo/frontend/src/app/features/terminal/renderer/terminalCanvas2dRenderer.ts`
  - `adlo/frontend/src/app/features/terminal/renderer/terminalRenderer.test.ts`
  - `adlo/frontend/src/app/features/terminal/renderer/terminalRendererTypes.ts`
  - `adlo/frontend/src/app/features/terminal/renderer/terminalWebglRenderer.ts`
- 依据：`.review-diffs/manifest-r2-rev1.md`、`review-brief.md`（R2 清理重点与 §5 强制项）、进度文件 `docs/root-cause-to-close/2026-12/progress-2026-12-26-081456.md`、.review-diffs/frontend-r1-rev1/2/3-report.md；只读本轮快照与工作区源码，未修改源码/配置/测试，未运行测试套件或 `check:changed`。R2 rev1 的 8 个 frontend 快照与 R1 rev4 逐字节相同（自 R1 rev3 零问题后无代码回归）。
- 清理核对结论：diff 新增状态/ref/回调/导出均被生产或公共入口消费（`preeditCaret`/`setPreeditCaret`、`syncPreeditCaret`、`isActiveRef`、`sentFocusRef`、`syncTerminalFocus`、`handleInputSelect`→`textarea onSelect`、`centerTerminalProfile`/`centerTerminalWorkspaceId` 及两个 setter→`CenterTerminalChooser` 下拉/创建路径；`shiftRangesForPreedit` 与 `resolveRenderRowCells` 被 Canvas2D/WebGL2 与测试消费）；`shiftRangeForPreedit`、`PreeditColumnShift.columns` 等被替换/删除的旧路径在仓库内零残留；焦点 cleanup 仅在 `sentFocusRef` 为真时向当前闭包 transport 发一次 `false`，与 `handleInputBlur` 互不重复；无临时诊断日志、无跨端 mock 或 i18n 遗留，渲染层/组件注释与实现逐句一致，测试标题与断言一致（WebGL/Canvas2D 双路径都有对应断言）。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- R1 rev1 F1（`resolveRenderRowCells` 注释称选区留在原位、与实现相反）：已关闭。`terminalRendererTypes.ts:179-186` 注释明确背景与几何字形固定、选区/搜索叠加层共用映射随文本移动；两个渲染器背景读原始 `row.cells`，叠加层走 `shiftRangesForPreedit`。
- R1 rev1 F2（选区/搜索叠加层未与文本共用几何字形感知映射）：已关闭。`resolvePreeditColumnShift` 为唯一映射源，`resolveRenderRowCells` 与 `shiftRangesForPreedit` 共用；Canvas2D/WebGL2 对 `row.selection`、搜索 matches/current 与 `selection` 全部按分段范围绘制，`cell.selected` 跳过固定几何字形；用例 `keeps selection and search overlays off fixed geometric glyph columns during preedit` 覆盖两渲染器。
- R1 rev2 F1（卸载/切 transport 或 session 时旧 transport 未收到 `Focus(false)`）：已关闭。`TerminalView.tsx:1344-1356` 的 effect cleanup 捕获当次 `effectiveTransport`，在 `sentFocusRef.current` 为真时发 `false` 并清零；新 effect 重置后经 `syncTerminalFocus` 向新 transport 补发当前值；测试断言跨会话切换最后两次调用为 `[[false],[true]]` 且 `unmount()` 后为 `false`。cleanup 与 `handleInputBlur` 通过 `sentFocusRef` 去重，无重复撤销。
- R1 rev2 F2（`PreeditColumnShift.columns` 只写不读）：已关闭。接口与返回值仅保留 `col`/`targets`，全仓无残留读取点。
- R1 rev3：无新增 finding（frontend R1 零问题口径）；本轮复核确认上述修复未在 R2 快照中回归或留下残留引用。

## 新增发现

- 无。

## 记录不修

- 可选清理（不影响行为，纯防御性冗余）：`TerminalView.tsx:534-541` 的 `clampIndex` 对 `HTMLTextAreaElement.selectionStart/End`（DOM 契约为 number 整数）保留了 `typeof value === 'number' && Number.isFinite(value)` / `Math.trunc` 兜底分支，`:2117` 又对 `preeditCaretIndex` 做了一次钳制；当前实现正确，可在后续顺手简化为单次 `Math.min/text.length` 钳制。
- 可选微优化：`TerminalView.tsx:548-551` 的 `useLayoutEffect` 将 `preeditCaret` 列入依赖，每次 caret 移动都会重跑 `positionImeOverlays`；overlay 的定位/尺寸只依赖 `preeditText` 与光标格，caret span 随文本节点自然排布，几何不随 caret 变化；无正确性问题，可留作后续优化。
- 可选防御简化：`terminalRendererTypes.ts:148-150` 的 `cols <= 0` 早退与随后的 `columns === 0` 判定在空行上重合（保留亦可读）；`:240-241` 对 `shiftRangesForPreedit` 入参 `start/end` 的双向 `cols - 1` 钳制属边界防御，现有调用方 `selectionRowRange`/帧数据已保证列范围合法。
- R1 rev2 已记录的夹具拟真度小项保持不修：`terminalRenderer.test.ts:1017-1020` 中 `rowSelection` 覆盖列 1-3 但 `row.cells[1]` 仍为 `selected:false`，当前断言不依赖该格。
- 文档/ADR/GLOSSARY 类漂移：本轮 frontend 文件未见需要记入 P5 台账的领域术语或 ADR 漂移；进度文件与设计文档由 P5 统一同步。

## 结论

- 需修复项：0
- critical/high/medium/low：各 0/0/0/0。
