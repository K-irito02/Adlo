## 范围

- scope：terminal-fit
- phase：r1
- rev：2
- 审查文件（rev2 快照）：
  - `adlo/frontend/src/app/components/terminal/XtermTerminal.tsx`
  - `adlo/frontend/src/app/components/terminal/__tests__/XtermTerminal.resizeGuard.test.tsx`
  - `adlo/frontend/src/app/features/terminal/terminalFitGuard.ts`
  - `adlo/frontend/src/app/features/terminal/terminalResizeController.ts`
  - `adlo/frontend/src/app/features/terminal/terminalXtermPool.ts`
  - `adlo/frontend/src/app/features/terminal/terminalPtyRuntime.ts`
  - `adlo/frontend/src/app/features/terminal/__tests__/terminalResizeController.test.ts`
- 需求真源：`docs/root-cause-to-close/2026-12/progress-2026-12-16-100804.md`（事项 4）、`adlo/src-tauri/tauri.conf.json`（minWidth 640 / minHeight 480）。
- 未运行任何测试或门禁；测试有效性均为读实现 + 读用例的删除性推演。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1（`terminalFitGuard.ts`/`XtermTerminal.tsx` 注释漂移）：**已关闭**。`terminalFitGuard.ts:3-9` 改为「最小化时容器被 CSS 最小尺寸托到约 200×120，直接 fit 会得到 23×6 极小网格」，与进度文件 P0 结论及测试 mock（容器 800×600、`proposeDimensions` 返回 23×6）一致；`:11-16` 说明不依赖窗口 focus/blur，恢复路径列出 ResizeObserver / `visibilitychange` / 窗口 `resize`，与 `XtermTerminal.tsx:173-181` 实际挂载的三个监听逐句相符。`XtermTerminal.tsx:94-97` 同步改为「约 200×120 → 23×6 网格」「跳过隐藏/视口坍缩/零尺寸状态」，并补上窗口 `resize` 恢复路径，与 `shouldFitTerminal`（`terminalFitGuard.ts:31-32`）一致。未发现「容器量出/塌缩到 23×6」「恢复仅靠 ResizeObserver 与 visibilitychange」等旧表述残留。
- F2（跨文件旧焦点门控注释残留）：**已关闭**。逐处核对：
  - `terminalResizeController.ts:26` → 「文档可见、视口未坍缩、容器与宿主非零且已挂载」；`:156` → 「文档隐藏 / 视口坍缩 / 容器零尺寸」，均与 `shouldFitTerminal` 的 `!document.hidden && !isViewportCollapsed() && clientWidth/Height > 0` 及组件侧 `canFit` 一致。
  - `terminalXtermPool.ts:559` → 「窗口 resize 补 fit 收敛」（已去掉「回焦」）；`XtermTerminal.tsx:180` 确有 `window.addEventListener('resize', ...)`。
  - `terminalPtyRuntime.ts:517-519` → 「视口坍缩到 144×19，容器被最小尺寸托到 200×120，直接 fit 会得到 23×6 极小网格」，与 P0 实测一致；后半句「焦点仍要交给终端」保留的是键盘焦点归属（`:535` `pooled.terminal.focus()` 确有执行），不是 fit 门控。
  - `terminalResizeController.test.ts:180` → 「面板隐藏 / 视口坍缩让 settle 到点时 canFit=false：本用例断言目标保留」，与本用例实际断言（`:181-189` canFit=false 时 `applyCalls` 为空，恢复后提交 90×24）相符。
  - 全目录检索 `焦点|失焦|回焦|focus|blur|焦点状态|windowFocused`：`features/terminal` 只剩 `terminalFitGuard.ts:11-12`（用于解释为何移除 focus/blur 门控）与 `terminalPtyRuntime.ts:516,519,535,578`（键盘焦点），`XtermTerminal.tsx` 无旧门控术语；`setWindowFocused` 零引用。
- F3（预存用例 `measures and reports once visible again` 标题与断言不符）：**已关闭**。`XtermTerminal.resizeGuard.test.tsx:289-314` 现先 `document.hidden = true` → `observer.trigger()` + `flushFrame()` + 200ms 后断言 `proposeDimensions` 与 `onResize` 均未调用；再 `document.hidden = false` → mock 80×30 → 派发 `visibilitychange` → `flushFrame()` + 冻结 120ms → 断言 `onResize` 恰好一次且参数 80×30。标题承诺的「恢复可见后再次测量上报」已有变红断言：删掉 `XtermTerminal.tsx:179` 的 `visibilitychange` 监听后恢复阶段无 `requestFit`，末段断言变红；删掉 `shouldFitTerminal` 的 `!document.hidden` 后首段 `not.toHaveBeenCalled()` 变红。

## 新增发现

- 无。

## 补充核对（非需修复，供记录）

- 新用例 `does not skip measurement when DOM blur fires without a paired focus (titlebar drag/maximize)`（`:223-239`）删除性推演成立：恢复旧 `windowFocused` 门控（window blur 置 false）后 `blur` 派发使 `canFit()` 为 false，`onResize` 不会以 100×30 被调用一次，用例变红。
- 新用例 `skips measurement while viewport is collapsed (minimized), then re-measures after restore`（`:241-269`）删除性推演成立：删 `!isViewportCollapsed()` 首段会测量而变红；删窗口 `resize` 监听末段无 `requestFit` 而变红；`beforeEach`（`:114-116`）补齐 `hidden=false` 与 1024×768 视口，避免前一用例的 defineProperty 残留污染。
- 阈值 `320×240` 与 `tauri.conf.json` 最小窗口 `640×480` 一致（阈值低于最小值），注释 `terminalFitGuard.ts:8,19` 表述准确。
- 本轮 rev2 快照内 terminal-fit 7 文件改动均为注释/测试修正，无生产逻辑变化；未发现新漂移或测试问题。

## 记录不修

- `terminalFitGuard.ts:23` 的 `isViewportCollapsed` 仍只被同文件 `shouldFitTerminal` 消费，导出可收窄为模块私有；可选风格优化，不算需修复。
- `terminalXtermPool.ts:559` 注释只列 `ResizeObserver / 窗口 resize`，未提 `visibilitychange`（实际也存在）；不是错误断言，属可读性补充，记录不修。
- `docs/architecture/features/terminal.md:44` 仍写旧门控措辞（rev1 已记），文档类留待主代理 P5 同步。

## 结论

- 需修复项：0
- critical/high/medium/low：0/0/0/0
