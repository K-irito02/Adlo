# R2 审查报告 — clipboard-image-zoom（rev3）

- 阶段：R2（清理维度：死代码 / 冗余守卫 / 多余防御 / 应删或降级的诊断日志）
- 快照：`.review-diffs/manifest-rev3.md`（base `09ebec6f613b3b6e22e7832057e12f034bd0e58b`，13 文件；本 scope 7 文件）
- 规约依据：`.agents/skills/root-cause-to-close/references/review-brief.md`、`AGENTS.md`、`adlo/AGENTS.md`、`.agents/rules/review-judgements.md`
- 约束遵守：未运行 `git diff/log/show`；未改源码/配置；未运行任何测试（无 vitest、无 `check:changed`、无 cargo test）；未启动 dev server / 浏览器，未占用端口，无后台进程；唯一写入本文件。

## 范围

归属本 scope 的 7 个文件（只读审阅）：

1. `adlo/frontend/src/app/features/clipboard-history/useImageZoomPan.ts`
2. `adlo/frontend/src/app/features/clipboard-history/imageZoomPan.ts`
3. `adlo/frontend/src/app/features/clipboard-history/__tests__/imageZoomPan.test.ts`
4. `adlo/frontend/src/app/features/preview/zoomPanMath.ts`
5. `adlo/frontend/src/app/features/preview/__tests__/zoomPanMath.test.ts`
6. `adlo/frontend/src/app/features/preview/MediaZoomViewport.tsx`
7. `adlo/frontend/src/styles/regions/leftbar-clipboard.css`

只读上下文（不产出 finding）：`ClipboardItemViewer.tsx`（`viewerRef` / `stageStyle` / `IMAGE_ZOOM_*` 消费点）、`mediaZoomLimits.ts`（`ZOOM_*` 契约）、`adlo_frontend_src_app_features_preview_MediaZoomViewport.tsx-rev3.diff`、`adlo_frontend_src_styles_regions_leftbar-clipboard.css-rev3.diff`（确认本轮快照仍含 `zoomPanMath` 抽取与 `__image-wrap → __image-stage` 取代）。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- **上轮 R1 主表：zero（见 `clipboard-image-zoom-r1-rev3-report.md` 结论）—— 无可复核主表项**。
  本轮按 R2 清理维度对 7 个文件独立复核；R1 rev3 的「记录不修」理由（拖拽状态机双份、`content` 回退视区、`fromZoom = 0` 不防等）经核对与当前代码一致，不重开、不重复计数。

## 新增发现

无。逐项给出本轮点名关注点的核对结论（均为「不构成需修复」）：

1. **`MediaZoomViewport` 的 `readContentSize` / `clampOffset` 是否有独立存在价值 —— 有，保留。**
   `readContentSize`（`MediaZoomViewport.tsx:93-100`）是本次抽取后**唯一**把 DOM 实测盒子折算成「未缩放内容尺寸」的地方（`getBoundingClientRect() ÷ layoutZoom`），`clampOffset`（`:102-111`）把它接到纯函数 `clampPanOffset` 上，两个调用点（`zoomAt:137`、`handlePointerMove:207`）共用；删掉任一者都会在调用点重复 `querySelector + rect 折算` 或重复 5 个字段的映射。属收敛而非 Middle Man。
2. **`Size` / `Point` 导入无未用项。** `Point` 用于 `ZoomView.offset`（`:31`）与 `readContentSize` 参数（`:93`）；`Size` 用于 `readContentSize`（`:93`）与 `clampOffset`（`:103`）。`useImageZoomPan.ts:3` 的两个类型同样都有读取点（`:61`、`:61` / `:72`、`:81`）。
3. **`useImageZoomPan` 无冗余 scale 判断。** `zoomTo` 的 `if (toScale === fromScale) return;`（`:101-103`）与 `resetZoom` 的 `if (scaleRef.current !== 1)`（`:127-129`）各守一条不同入口（滚轮/按钮在上下限处的空转 vs 复位时省一次父级 setState），互不覆盖；`canPan` 直接由 `scale > 1` 派生，无第二份判断。
4. **`applyOffset` / `offsetRef` 双写必要。** `offset` 供渲染（`stageStyle:225-228`），`offsetRef` 供 `onPointerDown`（`:179`）等 `[]` 依赖回调读取；`applyOffset`（`:92-95`）同时写 ref 是为了同一 tick 内连续 wheel 事件在 React 提交前也能读到最新平移量。`scaleRef` / `onScaleChangeRef`（`:65-70`）同理。
5. **`resetKey` effect（`:165-169`）与挂载初值重合但非缺陷。** 挂载时 `offset` 已是 `{0,0}`、`dragging` 已是 `false`、`dragRef` 已是 `null`，该 effect 只是再赋一个同值新对象（多一次无害渲染）；条目切换时必须复位，删除它会丢功能。不加 `resetKey` 比较守卫（会让 resetKey 变化与挂载走两条路径）。
6. **无遗留调试输出。** 全 scope 7 文件检索 `console.` / `[DBG-` 零命中；无「仅排障用」的诊断字段或日志。
7. **`imageZoomPan.ts` 无无消费者导出。** `IMAGE_ZOOM_MIN` / `MAX`（`ClipboardItemViewer.tsx:875-876,882-883`、测试）、`IMAGE_ZOOM_STEP`（`ClipboardItemViewer.tsx:867,889`）、`IMAGE_ZOOM_WHEEL`（`useImageZoomPan.ts:147`、测试 `:15`）、`clampImageScale`（`useImageZoomPan.ts:100`、测试）均有真实消费方。
8. **CSS 无被取代规则的残留。** `.adl-clipboard-viewer__image-wrap` 在 `adlo/**/*.{css,ts,tsx,js}` 已零命中；本轮新增的 `__image-stage` / `__image-stage-inner` / `.is-zoomed` / `.is-dragging` / `__image` 均有对应 class 读取点（`ClipboardItemViewer.tsx:752,761,764`），`safe center` 旧对齐已随旧规则一并删除。

## 记录不修

- `zoomPanMath.ts:17` 的 `AnchorOffsetParams` 与 `:50` 的 `ClampPanOffsetParams` 被 `export` 但无外部消费者（两个消费文件只导入 `anchorOffset` / `clampPanOffset` / `Point` / `Size`）。可去掉 `export` 关键字；纯可见性收口，不改行为，属可选清理。
- `leftbar-clipboard.css:638` `.adl-clipboard-viewer__image-stage` 的 `position: relative` 无绝对定位后代（`__image-stage-inner` 与 `<img>` 都是常规流；该元素也未设 `z-index`，不构成层叠上下文）。是无用声明，可删；不影响渲染结果。
- 拖拽状态机（`DragState` 形状、`DRAG_THRESHOLD_PX = 4`、pointerdown/move/up 三段、`setPointerCapture`）在 `useImageZoomPan.ts:7-16,171-223` 与 `MediaZoomViewport.tsx:27,67-74,171-228` 各一份。沿用 R1 rev3「记录不修」理由（设计文档反目标 #2：本轮不动中心预览的受控 API，另起 `usePointerPan` 任务），本轮不要求抽取。
- `useImageZoomPan.ts:133-134,150` 的 `zoomToRef` 属防御性间接层：`zoomTo` 的依赖（`applyOffset` / `readContent` / `readViewport`）都是稳定 `useCallback`，直接闭包也不会过期。保留它使监听器在依赖将来变化时仍只装一次，理由在注释中写明，不要求删除。
- `MediaZoomViewport.tsx:83-89` 的 `readViewport` 返回匿名 `{ width, height }` 而非已引入的 `Size`；与 `clampOffset` 的 `size: Size` 形参靠结构类型对接。仅类型书写不统一，建议顺手统一为 `Size`，不影响行为。
- `MediaZoomViewport.tsx:93` / `:103` 的形参名 `size` 实为视口尺寸（与 `content` 的「内容尺寸」相对），`clampOffset(next, nextZoom, size, layoutZoom)` 更是连续两个比例参数（`nextZoom` / `layoutZoom` 在 `handlePointerMove:207-212` 处传同值）。读起来易错位，但调用点少且各有 `clampPanOffset` 具名对象兜底；仅命名可读性，不改。
- `MediaZoomViewport.tsx:96`（`!rect || rect.width <= 0 || …` 时回退视口尺寸）与 `useImageZoomPan.ts:84-86` 的同类回退属系统边界（DOM 未挂载 / 首帧 rect 为 0），非「根因修好后多余的防御」，保留。

## 结论

- 需修复项：0
- critical/high/medium/low：各 0 / 0 / 0 / 0
- 本轮零问题：`zoomPanMath` 抽取后 `MediaZoomViewport` 无遗留包装（`readContentSize` / `clampOffset` 各有 DOM 读取职责，两处调用点共用）；`useImageZoomPan` 的守卫与 ref 双写均各有独占入口，无冗余分支；scope 内无 `console.*` / `[DBG-` 遗留；`imageZoomPan` 四个常量与 `clampImageScale` 全部有消费者；CSS 旧 `__image-wrap` 规则已彻底移除，仅余一条 `position: relative` 无绝对定位后代（可选清理，见「记录不修」）。
