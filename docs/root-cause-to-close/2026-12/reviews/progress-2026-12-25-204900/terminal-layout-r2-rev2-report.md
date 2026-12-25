## 范围

- scope：terminal-layout
- phase：r2（清理轮）
- rev：2
- 审查文件（20）：`adlo/frontend/src/app/features/terminal/TerminalPanel.tsx`、`index.ts`、`terminalPaneActions.ts`、`terminalPaneLayout.ts`、`terminalPtyRuntime.ts`、`useTerminalPaneActions.ts`、`useTerminalPaneController.ts`、`useTerminalPaneLayout.ts`、`useTerminalPanel.ts`、`useTerminalSplitShortcuts.ts`、`__tests__/*`（6 个：TerminalPanel、terminalPaneActions、terminalPaneLayout、terminalPtyRuntimeSingleton、useTerminalPaneLayout、useTerminalSplitShortcuts）、`adlo/frontend/src/app/stores/persisted/__tests__/pruneWiring.test.ts`、`adlo/frontend/src/app/stores/slices/terminalSlice.ts`、`terminalSliceTypes.ts`、`__tests__/terminalSlice.test.ts`
- 需求真源：`docs/root-cause-to-close/2026-12/progress-2026-12-25-204900.md` 事项 1–9 + P4 日志（docs 本身留 P5）。
- 快照：`.review-diffs/manifest-r2-rev2.md`（base `4191d4471`）；逐文件读 rev2 diff 与工作区最终源码，并与 rev1 diff 比对确认本 rev 仅改动 5 个文件（`terminalPaneLayout.ts`、`useTerminalPaneLayout.ts`、`useTerminalPaneActions.ts`、`terminalSlice.ts`、`terminalPaneLayout.test.ts`），其余文件沿用 rev1 零问题结论。
- R2 口径：验证上一轮主表 F1–F3 是否关闭，并检查本轮修复是否引入回归/契约错误。本 scope 无 CSS 文件（`terminal-panel.css` 属 terminal-ui），不做计算样式复验。
- 只读静态审查 + 删除性推演；未运行测试套件、未启动 dev server/浏览器、未占端口、未执行 git 命令。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1（low，死代码：rect-only 过渡分支）— **已关闭**。`terminalPaneLayout.ts:825` 改为 `readRects(raw.freeRects)`（去掉 `raw.rects` 兜底）；`:866-872` 第二分支仅接受 `'tree' in value || 'freeRects' in value`，`freeRects: readRects(value.freeRects)`（去掉 `value.rects` 兜底）；`:833-837` 注释已删除「过渡 rect-only 条目」说明。生产路径确认唯一读盘入口为 `registry.ts:1187` 的 `normalizePaneLayoutMap`，旧版 v0.1.11 `colFractions/rowFractions` + `rects` 仍由 legacy 分支迁移。测试已迁移：`terminalPaneLayout.test.ts:353-355` 新增「rect-only 条目不再被接受」断言（回退第二分支会变红），`:326-327` 旧版 free 迁移用例改经 `normalizePaneLayoutMap` 归一化后传入 `normalizePaneLayout`，`interim` 夹具与旧「过渡 rect-only 布局」用例已删除。
- F2（low，文档：terminalSlice 注释含已删除的 Reorder）— **已关闭**。`terminalSlice.ts:103` 现为「窗格集合只能经 terminalAddPane/Remove/Swap 变更」，与接口及实现（已无 `terminalReorderPanes`）一致；全仓无 `terminalReorderPanes` 残留。
- F3（low，死代码/冗余守卫合并项 4 处）— **已关闭**：
  1. `useTerminalPaneLayout.ts:173` 改为 `const treeNeeds = treeMissing || treeRemoved;`（删去恒被 `treeMissing` 蕴含的 `paneIds.length > 0 && !layout.tree`）；
  2. `useTerminalPaneLayout.ts:297-298` 改为 `Math.min(0.45, MIN_PANE_W / width)` / `Math.min(0.45, MIN_PANE_H / height)`（`measureGridContent` `:89-90` 的 `|| 1` 保证 width/height ≥ 1）；
  3. `terminalPaneLayout.ts:183-184` 改为 `[...colFractions]` / `[...rowFractions]`（删去不可达的等长三元）；
  4. `useTerminalPaneActions.ts:8` 的 `TerminalPaneActions` 去掉 `export`，全仓仅本文件返回类型使用，无外部 import。
- 删除性推演复核：上述 4 处与 F1/F2 均为等价简化，未改变既有行为；改动后的现有断言（含 `terminalPaneLayout.test.ts`、`useTerminalPaneLayout.test.ts`、`terminalSlice.test.ts`）不依赖被删除分支。

## 新增发现

- 无。本轮 5 个改动文件均为最小等价清理：无新导出/新分支/新字段，无注释与实现漂移；`normalizePaneLayoutMap` 注释与新分支逐句相符；`TerminalPaneActions` 保持文件内类型契约；未发现回归或契约错误。

## 记录不修

- `terminalPaneLayout.ts:181-182` 的 `Math.max(1, cols)` / `Math.max(1, rows)`：两个调用方（`buildAutoGridTree` 与 `normalizePaneLayout`）的 cols/rows 均来自 `computeGrid` 恒 ≥ 1，属防御性下限钳制；非本轮 rev2 修改引入，且改动会牵动 `buildGridTree` 循环边界，按 R2 复审收敛口径不重开，保留为廉价不变量守卫。
- `useTerminalPaneLayout.ts:273-280` 的 `registerDrag` 返回 `teardown` 但两处调用方均忽略返回值：纯风格/可选简化，沿用 rev1 记录不修结论。
- `terminalPaneLayout.ts` 的 `SplitLeaf`/`SplitBranch` 类型导出：测试构造夹具使用、属公开联合类型组成成员，沿用 rev1 结论。
- `ownGet`/`ownSet` 与 `ownGetRect`/`ownSetRect` 两份等价小助手：纯风格/可选复用整理，沿用 rev1 结论。
- 文档与 P5：`docs/operations/ui-manual/rightpanel/tools/terminal.md`、`docs/root-cause-to-close/2026-12/progress-2026-12-25-204900.md` 及 `GLOSSARY.md` 终端布局词条留 P5 同步。
- 本 scope 无 CSS 改动，无 no-op transition/animation 需核；无计算样式取证项。

## 结论

- 需修复项：0
- critical/high/medium/low：0 / 0 / 0 / 0。
