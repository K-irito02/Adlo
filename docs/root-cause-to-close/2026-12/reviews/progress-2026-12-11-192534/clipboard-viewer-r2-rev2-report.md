## 范围

- scope：clipboard-viewer；phase：r2；rev：2（快照 `.review-diffs/manifest-r2-rev2.md`，base `4cd67b992`，只看 r2 rev2 快照）
- 文件（9，manifest `## Scope ownership` 归本 scope）：
  - `adlo/frontend/src/app/features/clipboard-history/ClipboardItemViewer.tsx`
  - `adlo/frontend/src/app/features/clipboard-history/ClipboardHistoryList.tsx`
  - `adlo/frontend/src/app/features/clipboard-history/useImageZoomPan.ts`
  - `adlo/frontend/src/app/features/clipboard-history/imageZoomPan.ts`
  - `adlo/frontend/src/app/features/clipboard-history/__tests__/ClipboardItemViewer.test.tsx`
  - `adlo/frontend/src/app/features/clipboard-history/__tests__/ClipboardHistoryList.test.tsx`
  - `adlo/frontend/src/app/features/clipboard-history/__tests__/imageZoomPan.test.ts`
  - `adlo/frontend/src/app/i18n/zh-CN/utilities.ts`、`adlo/frontend/src/app/i18n/en-US/utilities.ts`
- 审查视角：只做清理（死代码 / 无消费方的导出与返回字段 / 多余防御与重复守卫 / 诊断日志 / 失效注释与 i18n / 可选简化）；正确性已由 R1 判定，不复审。
- 本轮增量定位：r2 rev2 的 9 份快照中 8 份与 r2 rev1 字节数一致（无变化），唯一改动是 `useImageZoomPan.ts`（16310 → 16175 字节）；两份 diff 的 hunk 头由 `@@ -137,39 +213,72 @@` 变为 `@@ -137,39 +213,64 @@`，即新文件恰好少 8 行，与 rev1 报告 F1 指认的 8 行卸载 effect 一一对应。
- 只读：未改源码/配置，未跑 git、未跑 vitest / `check:review`、未启动 dev server 或浏览器，无端口占用。测试有效性用「读实现 + 删除性推演」，未实跑。
- `docs/**`、ADR 0041 / GLOSSARY 的口径按派发约定留给 P5，不计入本报告。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1（r2 rev1，low，死代码：`useImageZoomPan.ts` 独立卸载 effect 重复释放 ResizeObserver）——**已关闭**。
  - 删净证据：当前源码 `useImageZoomPan.ts:229-251` 的 `observerRef` 生命周期只存在于 `setViewportElement` 回调内（`:236-237` 先 `disconnect()` 再置 `null`，`:243-247` 新建并持有）；`:253-261` 已只是 `resetKey` 的条目切换 effect，文件内不再有 `useEffect(() => () => …)` 形态的卸载清理（grep `ResizeObserver|disconnect|observer` 命中仅 `:229/:236/:237/:243/:244/:245/:246`）。
  - 回调仍覆盖卸载路径：`<div ref={imageZoom.viewportRef}>`（`ClipboardItemViewer.tsx:954`）在卸载/条件切换时由 React 以 `null` 调用该回调，因此 observer 断开与监听器摘除仍在同一处闭环，删除 effect 不残留未释放资源。
  - 无残留引用：`useEffect` 仍被 `:254` 的条目切换 effect 使用（导入未变成死导入）；`observerRef` 仍被 ref 回调使用（无悬空声明）；scope 内测试无任何 `disconnect` / 调用次数断言（删除性推演：本次删除不会让任何用例变红，也不需要新增回归用例——被删的只是空操作）。
  - 注释未漂移：接口注释 `:32`「挂载时接管滚轮与尺寸观察，卸载时摘除」在删除后仍与唯一挂载/摘除点（`setViewportElement`）逐句相符。

## 新增发现

- 无。本轮改动是纯删除（8 行），删除区内无注释、无导出、无 i18n 文案；未引入回归或契约错误，其余 8 份快照与 r2 rev1 一致（该轮已零新增 finding）。

## 记录不修

- 上轮「记录不修」6 条（`setOffset`/`applyOffset` 两套写法、bounds 双推导、`handleZoom` 命名、header 复用 browser i18n 键、`items` 有而 `onSelectItem` 缺省时按钮可用态、以及已核对无遗留项）按派发约定不在 R2 重开；本轮改动未触及这些位置（`useImageZoomPan.ts:107/167/257` 与 rev1 完全一致）。
- 可选简化（不计需修复）：`setViewportElement` 的 `observerRef.current?.disconnect(); observerRef.current = null;` 对「首次挂载（ref 仍为 null）」而言是空操作，属正常防御，无需改写。

## 结论

- 需修复项：0
- critical/high/medium/low：0 / 0 / 0 / 0
