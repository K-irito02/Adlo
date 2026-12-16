## 范围

- scope：terminal-fit
- phase：r2
- rev：2
- 审查文件（本轮 r2-rev2 快照，7 个文件均有 owner）：
  - `adlo/frontend/src/app/components/terminal/XtermTerminal.tsx`
  - `adlo/frontend/src/app/components/terminal/__tests__/XtermTerminal.resizeGuard.test.tsx`
  - `adlo/frontend/src/app/features/terminal/__tests__/terminalResizeController.test.ts`
  - `adlo/frontend/src/app/features/terminal/terminalFitGuard.ts`
  - `adlo/frontend/src/app/features/terminal/terminalPtyRuntime.ts`
  - `adlo/frontend/src/app/features/terminal/terminalResizeController.ts`
  - `adlo/frontend/src/app/features/terminal/terminalXtermPool.ts`
- 本轮与 r2-rev1 的快照对比（对 `.review-diffs` 下 7 个 `*-r2-rev1.diff` 与 `*-r2-rev2.diff` 做 SHA-256 比对，未用 git diff/log/show）：仅 `terminalFitGuard.ts` 有变化，其余 6 个文件逐字节相同；变化仅为 `export function isViewportCollapsed()` → `function isViewportCollapsed()`（模块私有），并同步删除已随 focus 门控移除的 `setWindowFocused` / blur·focus 监听及 HMR dispose 代码块（对应 r1-rev2 基线）。
- 未运行任何测试或门禁；结论基于工作区源码与 r2-rev2 快照的删除性推演与引用检索。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- R2 rev1 F1（low，死代码）：`terminalFitGuard.ts:23` `isViewportCollapsed` 带 `export` 但无跨文件/测试消费方 → **已关闭**。
  - 证据：r2-rev2 `terminalFitGuard.ts:23` 改为 `function isViewportCollapsed(): boolean`（无 `export`）；在工作区 `adlo/frontend/src` 检索 `isViewportCollapsed` 仅命中 `terminalFitGuard.ts:23`（定义）与 `:32`（同文件 `shouldFitTerminal` 内调用），无其他引用；`shouldFitTerminal` 仍为唯一导出且行为不变（`!document.hidden && !isViewportCollapsed() && el.clientWidth > 0 && el.clientHeight > 0`）。
  - 回归核查：本次仅收缩导出面、未改逻辑，其他 6 个文件与 r2-rev1 逐字节相同；`setWindowFocused` 全仓零引用，测试仍经公共入口 `shouldFitTerminal` / 组件行为断言，删除性推演不变。未引入回归。

## 新增发现

- 无（Spec 轴：门控/恢复链路与注释、测试断言仍逐句一致；Standards 轴：死代码项已消除，无本轮修复引入的回归或契约错误）。

## 记录不修

- r2-rev1 已记录项沿用：`terminalFitGuard.ts:19` 注释「小于该值」与实现 `<=` 在边界（320×240）表述略松，可选措辞；`terminalXtermPool.ts:559` 注释未列 `visibilitychange`；`XtermTerminal.tsx:174-178` 冗余 `if (!document.hidden)` 保持；诊断日志为既有 `TEST` 门控排障日志。均非本轮修复引入。
- `docs/architecture/features/terminal.md:44` 旧门控措辞留 P5 同步（文档类）。

## 结论
- 需修复项：0
- critical/high/medium/low：0/0/0/0
