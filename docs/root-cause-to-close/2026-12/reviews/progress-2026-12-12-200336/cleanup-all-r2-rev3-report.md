## 范围

- scope：cleanup-all
- phase：r2
- rev：3
- 快照：`.review-diffs/manifest-r2-rev3.md`，只读 `*-r2-rev3.diff`（34 个 review 文件；生成物与 docs 分组按 manifest 跳过）。
- 与本轮 rev2 快照逐文件比对：只有 2 个文件变化——`PluginsPanel.tsx`（+356B，仅 `handlePanelClick` JSDoc）、`xtermCursorReflow.test.ts`（+251B，缺字段用例改为逐字段循环）；其余 32 个 review 文件 diff 体积逐字节相同，只读核对上下文，不重复产出 finding。
- 只读核对（上下文）：`xtermCursorReflow.ts:140-158`（字段守卫）、`tests-ack-r2-rev3.md:27`（新增用例声明）、`PluginsPanel.tsx:50-68 / 408-417`（列表与 JSDoc 口径）。
- 未运行测试、git 或 dev server，未占用端口；除本报告外未写文件。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- **rev2 F1（low，文档：`handlePanelClick` JSDoc 仍把对话框 / 菜单列为保留区）— 已关闭。**
  - `PluginsPanel.tsx:414-416` 现为「保留区（工具栏、列表/树行、导航列拖拽手柄）的点击不取消：这些控件直接作用于选中分类或属于侧栏结构。对话框 / 菜单由 portal 渲染到 body，不在 `aside` 子树内，不会进入本 handler，因此不需要登记为保留区」。
  - 与选择器列表 `:58-68`（无 `[role="dialog"]` / `[role="menu"]` / `.adl-sidebar-menu`）以及列表注释 `:55-56` 完全一致；不再宣称对话框 / 菜单按钮「直接作用于选中分类」。rev1 的不可达选择器删除、portal 说明均保持有效。

- **rev2「记录不修」：tests-ack 删除性声明偏乐观 — 已关闭。**
  - `xtermCursorReflow.test.ts:202-218` 的缺字段用例改为对 `resize / x / y / ybase / _cols / lines` 逐字段删除：每轮只删一个字段、其余 5 项齐全，因此删除字段守卫中的任意一条，对应循环项都会通过剩余校验、被打上 `__adlCursorReflowPatched`，`toBeUndefined()` 变红。`tests-ack-r2-rev3.md:27` 的「删除任一字段守卫」与实现一致。
  - 删除性推演逐项核对：删 `resize` 校验 → 循环项 `resize` 红；删 `x` / `y` / `ybase` / `_cols` 校验同理；删 `lines` 校验 → 循环项 `lines` 红（其余 5 项齐全）。删整个守卫块时首轮 `resize` 即红。无空转。

- **无回归 / 新死代码**：`base` 对象在循环内逐项浅拷贝并使用，无未用局部变量；JSDoc 改动不影响 `handlePanelClick` 逻辑（`onClick` 仍只挂 `<aside>`，`target.closest(PANEL_KEEP_SELECTION_SELECTORS)` 未变）；其余 32 个文件与 rev2 一致。

## 新增发现

- 无。

## 记录不修

以下为前两轮已核实、本轮仍成立的事项（不进主表）：

- 保留选择器的防御性冗余（R1 rev3 已判为可读清单）：终端 `KEEP_SELECTION_SELECTORS` 的 `.adl-multitree-entry__header` / `__empty-btn` / `.adl-tool-list__item--terminal-tab` 均被 `.adl-multitree-entry` 覆盖；插件列表 `.adl-plugin-flat__row` 与 `.adl-filetree__row` 是同一行节点的两个类名，删任一项不改行为。
- `PluginsPanel.tsx:419` 的 `handlePanelClick` 形参仍写 `React.MouseEvent<HTMLDivElement>`（实际挂 `<aside>`、未用 `currentTarget`）；纯类型措辞，无行为影响。
- 终端诊断日志 `XtermTerminal.tsx:111-121` 的 `resize.measure` 每次 settle 打印容器宽高，与池 `termDebug('grid.applied')` 部分重叠；排障期保留，若后续降噪可合并。
- `xtermCursorReflow.ts:72/79` 的 `guard < 10_000` 与 `group.lengths[...] ?? 0` 为防御写法（终止条件已由 `start > 0` / `end < maxAbs` 保证），无行为影响。
- `xtermCursorReflow.test.ts:99-100` 连装两次仍只作烟测，注释「不叠加包装」没有对应断言；`__adlCursorReflowPatched` 在当前生产调用路径（创建 / RIS 重建新 Buffer）不会二次命中，属可接受防御。
- `heatmap-y-axis.tsx:48` 的 `Y_AXIS_LABEL_HALF_PX = 8` 依赖 `text-xs` 行高 16px，生产调用方均未传会改行高的 `className`；R1 rev3 已记录。
- `heatmap-layout.ts` 的单元格 1/1000 px 取整 + `chartWidth` 整像素取整 + `scrollbar-gutter: stable` 是三层不同机制的兜底，各有 R1 复核与测试/证据，非重复防御，不动。
- 文档留 P5：`docs/knowledge-base/interaction/terminal/**`、`docs/operations/ui-manual/**`、进度文件仍可能描述「清空内容」按钮、`:focus-within` 显露、shell 60ms 限频 / 100ms settle / 250ms 上报去抖或旧字段清单，统一交 P5 同步。

## 结论

- 需修复项：0
- critical/high/medium/low：0 / 0 / 0 / 0
