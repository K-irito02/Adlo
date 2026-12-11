## 范围

- scope：clipboard-viewer；phase：r1；rev：3（快照 `.review-diffs/manifest-r1-rev3.md`，base `4cd67b992`）
- 审阅文件（均在本轮 rev3 快照内）：`ClipboardItemViewer.tsx`、`ClipboardHistoryList.tsx`、`useImageZoomPan.ts`、`imageZoomPan.ts`、`__tests__/ClipboardItemViewer.test.tsx`、`__tests__/ClipboardHistoryList.test.tsx`、`__tests__/imageZoomPan.test.ts`、`i18n/zh-CN/utilities.ts`、`i18n/en-US/utilities.ts`
- 本轮为「上一轮 1 条 low 的定向复核」：逐文件比对 rev2/rev3 快照，**唯一改动是 `ClipboardItemViewer.tsx:53` 的模块级注释**（rev2 之前冻结的 `index` 哈希由 `f33cd611a` 变为 `e48325ddc`，其余 8 个文件的 rev3 快照与 rev2 逐字节一致）。
- `clipboard-styles` 的 CSS 只作理解上下文（核对图片导航按钮的显现条件），不在本 scope 产出 finding。
- 未启动 dev server / 浏览器，无端口占用；未运行任何测试套件，测试有效性来自读实现 + 删除性推演。
- `docs/**`、ADR 0041 / GLOSSARY 的口径变更按派发约定留在 P5 台账，不计入本轮结论。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- **F1 [low] `ClipboardItemViewer.tsx:53` 注释仍写「100% = 适应窗口」：已关闭。**
  现文为「文本字号缩放范围与步长；图片缩放的口径与步长见 imageZoomPan（100% = 实际像素）」，
  与 `imageZoomPan.ts:1`「口径：100% = 图片实际像素」、`:3`「相对图片原生像素，即 100%」、
  `useImageZoomPan.ts:337-338`（`width: natural.width * effectiveScale`）、
  `ClipboardItemViewer.tsx:1115-1127`（读数/`min`/`max` 取 `imageZoom.scale`/`bounds`）一致。
  新措辞只做「口径 + 步长」的交叉引用、不再复述上下限数值，指向的模块确实定义了
  `IMAGE_ZOOM_STEP` 与 `clampImageScale`/`imageZoomBounds`，未出现新的复述漂移；
  断言「100% = 实际像素」可由 `imageStyle` 的 `natural × scale` 直接证明，不属无据的绝对断言。

## 新增发现

- 无。本轮唯一改动是上述注释，未引入代码、测试或 i18n 变化；rev3 相对 rev2 无回归。

## 记录不修

- `ClipboardItemViewer.tsx:204`「悬停图片主内容区才显现」：`leftbar-clipboard.css:706-712` 还包含
  `:focus-within` 与 `@media (hover: none), (pointer: coarse)` 常显分支（键盘聚焦 / 触屏）。首屏交互
  描述成立，组件注释未展开另两种入口；上一轮已记录，可随 P5 文案同步补一句，本轮不阻塞。
- `actualSize()` 在恰好 100% 时不回中：`zoomTo(1)` 在 `toScale === fromScale` 时提前返回，
  「100% 且被拖偏」时点读数不会把平移归零（「适应窗口」/双击会）。rev1 既有行为，非本轮引入；
  若要修，`actualSize` 可先 `applyOffset({0,0})`。
- 卸载兜底的潜在同条目双写：非放弃路径先 `void commitIfEditingRef.current()`，成功后才 `delete`
  当前条目暂存稿，紧接着的 for 循环同步再写同一 id 的旧稿；「保存曾失败 → 回到该条目继续编辑 →
  父级直接卸载」时旧稿可能晚于新内容落地。rev1 已有该循环，rev3 未改其语义；可选加固（先 await
  commit 再 flush，或循环跳过 `id === itemIdRef.current`）。
- ADR 0041 / GLOSSARY / 进度文件的口径变更按派发约定由 P5 统一同步，不计入本轮主表。

## 结论

- 需修复项：0
- critical/high/medium/low：0 / 0 / 0 / 0
