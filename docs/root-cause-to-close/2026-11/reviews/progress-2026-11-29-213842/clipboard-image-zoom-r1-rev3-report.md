# R1 复审报告 — clipboard-image-zoom（rev3）

- 阶段：R1（正确性，第 3 轮定向复审；收敛口径：上一轮主表 finding 是否关闭 + 本轮修复引入的回归/契约错误）
- 快照：`.review-diffs/manifest-rev3.md`（base `09ebec6f613b3b6e22e7832057e12f034bd0e58b`，13 文件；本 scope 7 文件）
- 规则依据：`.agents/skills/root-cause-to-close/references/review-brief.md`、`AGENTS.md`、`adlo/AGENTS.md`、`.agents/rules/review-judgements.md`、`mandatory-testing.md`
- 约束遵守：未运行 `git diff/log/show`；未改源码/配置；未运行任何测试套件（无 vitest、无 `check:changed`、无 cargo test）；仅用一条 `node -e` 做浮点纯算术复算（不加载测试框架、不写文件、不占端口）；未启动 dev server / 浏览器，无后台进程。唯一写入本文件。

## 范围

归属本 scope 的 7 个文件（只读审阅）：

1. `adlo/frontend/src/app/features/clipboard-history/useImageZoomPan.ts`
2. `adlo/frontend/src/app/features/clipboard-history/imageZoomPan.ts`
3. `adlo/frontend/src/app/features/clipboard-history/__tests__/imageZoomPan.test.ts`
4. `adlo/frontend/src/app/features/preview/zoomPanMath.ts`
5. `adlo/frontend/src/app/features/preview/__tests__/zoomPanMath.test.ts`
6. `adlo/frontend/src/app/features/preview/MediaZoomViewport.tsx`
7. `adlo/frontend/src/styles/regions/leftbar-clipboard.css`

只读上下文（不产出 finding）：`ClipboardItemViewer.tsx`（`IMAGE_ZOOM_STEP` 消费方、`ZoomReadout` 接线）、`zoomPercent.ts`（`formatZoomPercent` 走 `Math.round`）。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- **上轮 F1（low，`useImageZoomPan` 头注释「整页跟着缩放」与 `:137` 矛盾）—— 已关闭**。
  `useImageZoomPan.ts:52` 现为「…`preventDefault()` 会失效、浏览器模式下会连带滚动整页。」，与 `:137`「（浏览器模式下会连带滚动整页）」措辞一致。全文件检索 `整页` 仅命中 `:52`、`:137` 两行，`整页跟着缩放` / `缩放整页` 在本 scope 内已无残留（`grep -n` 结果为空）。语义也成立：`onWheel`（`:145-156`）只按 `deltaY` 正负选倍率、无修饰键分支，普通滚轮不调 `preventDefault()` 时的默认行为是滚动而非页面缩放。
- **上轮 F2（low，`imageZoomPan.ts` 尾数示例 `1.1000000000000001` 就是 1.1）—— 已关闭**。
  `imageZoomPan.ts:12` 现举 `1.2100000000000002`。复算：`1.1 * 1.1 === 1.2100000000000002`（`String()` 输出同样的 18 位尾数），确实是会原样透出到 `transform` 字符串的尾数；`(1.2100000000000002).toFixed(2) === "1.21"`。注释结论「直接写进 `transform` 字符串与用例断言（工具栏读数走 `Math.round`，本就不受影响）」三点均与代码相符：`useImageZoomPan.ts:232` 的 `transform` 直接内插 `scale`；`imageZoomPan.test.ts:15` 断言 `1.21`；`zoomPercent.ts:27` 的 `formatZoomPercent` 走 `Math.round(value * 100)`。
- **上轮 F3（low，新用例 `1.1 − 0.1` 空转、删 `.toFixed(2)` 仍绿）—— 已关闭**。
  该断言已删除（`imageZoomPan.test.ts` 现 19 行，`IMAGE_ZOOM_STEP` 也已从 import 移除，无未使用导入）。替换后的两条断言删除性推演均变红：
  - `imageZoomPan.test.ts:15` `clampImageScale(1.1 × 1.1)`：带 `toFixed(2)` 得 `1.21`，去掉后得 `1.2100000000000002` ⇒ `toBe(1.21)`（`Object.is`）变红。
  - `imageZoomPan.test.ts:17` `clampImageScale(2.999999)`：`2.999999` 在 `[0.25, 4]` 内不被上下限改写，带 `toFixed(2)` 得 `+("3.00") = 3`；去掉后得 `2.999999` ⇒ `toBe(3)` 变红。
  - 复算证据（`node -e`，纯算术）：`with toFixed: 1.21 / 3`、`without: 1.2100000000000002 / 2.999999`、`red first? true red second? true`。用例标题「aligns the result to two decimals…」与两条断言一致，不再有空断言。
- **上轮已关闭项 F2（medium，400% 上限断言）、F4（low，-0 注释）**：本轮相关代码无变化（`imageZoomPan.ts` 上限常量与 `Math.min` 顺序未动；`zoomPanMath.ts:75-79` 的 `maxX === 0 ? 0 : …` 守卫与注释原样），维持关闭，不重开。

## 新增发现

无。本轮三处改动（`useImageZoomPan.ts:52` 措辞、`imageZoomPan.ts:12` 示例、`imageZoomPan.test.ts:15-17` 断言）逐一核对后未引入回归：

- `useImageZoomPan.ts` 契约未变：`zoomTo` 仍先 `clampImageScale` 再以 `fromScale` 计算 `anchorOffset` / `clampPanOffset`；`canPan: scale > 1`；wheel 监听仍是原生 `{ passive: false }` 且经 ref 回调挂载/摘除。
- `imageZoomPan.ts` 的 `IMAGE_ZOOM_STEP` 仍有真实消费方（`ClipboardItemViewer.tsx:867`、`:889`），测试文件去掉该导入后不产生死导出、也不产生未使用导入。
- `MediaZoomViewport.tsx`、`zoomPanMath.ts`、`zoomPanMath.test.ts`、`leftbar-clipboard.css` 本轮快照内容与上轮审核过的形态一致（快照体积未变），未发现新回归。

## 记录不修

- 拖拽状态机在 `useImageZoomPan` 与 `MediaZoomViewport` 各一份（约 50 行同形）：沿用上轮理由（设计文档「反目标 #2」本轮不动中心预览受控 API，另起 `usePointerPan` 任务）。
- `zoomPanMath.test.ts` 用例 1（offset 为 0 的中心锚点）与用例 4（可逆）对单项变异不敏感：沿用上轮理由（比例项/锚点项已由用例 2/3 变红保护）。
- 窗口尺寸变化后不重新钳制 `offset`：沿用上轮理由（与 `MediaZoomViewport` 同行为，下一次交互或双击复位即自愈）。
- `<img>` 缺失时 `content` 回退视区：沿用上轮理由（图标始终在视区内）。
- `anchorOffset` 不防 `fromZoom = 0`：沿用上轮理由（唯一入口 `clampImageScale` 保证 ≥ 0.25）。
- `imageZoomPan.test.ts:16` 的注释「就地输入/连乘攒出的长尾」用「就地输入」描述 `2.999999` 的来源，而 UI 侧不存在把原始长尾值直接送进 `zoomTo` 的入口（键盘输入经 `clampZoomRatio` 已对齐两位）。断言本身成立（测的是 `clampImageScale` 的取整口径），仅措辞可再精确；属可选润色，不改变行为或事实，不进主表。
- 其他 scope（不计数，供主代理转交）：`ClipboardItemViewer.test.tsx:885` 的标题「prevents the page zoom」仍把普通滚轮的默认行为说成「page zoom」（实际是滚动），属 `clipboard-viewer-close` owner，rev3 未改动。

## 结论

- 需修复项：0
- critical/high/medium/low：各 0 / 0 / 0 / 0
- 上轮三条 low 全部关闭，本轮零问题；「记录不修」项沿用 rev2 理由，无异议。
