## 范围

- scope：terminal-ui
- phase：r1
- rev：3
- 文件（17）：`adlo/frontend/src/app/components/Tooltip.tsx`、`components/terminal/{TerminalAddPaneButton,TerminalLayoutCard,TerminalPaneActions,TerminalPaneGrid,TerminalPaneView}.tsx`、`components/terminal/__tests__/{TerminalAddPaneButton,TerminalAddPaneButton.tooltip,TerminalLayoutCard,TerminalPaneGrid,TerminalPaneView}.test.tsx`、`features/center/{CenterTerminalView.tsx,__tests__/CenterTerminalView.test.tsx,useTerminalView.ts}`、`hooks/useTooltip.ts`、`icons/terminal-pane.tsx`、`styles/regions/rightpanel/terminal-panel.css`
- 本轮相对 rev2 仅变化 2 个文件：`adlo/frontend/src/app/components/terminal/__tests__/TerminalAddPaneButton.tooltip.test.tsx` 与 `adlo/frontend/src/app/features/center/useTerminalView.ts`；其余 15 个文件与 rev2 逐字节相同，沿用 rev2 已确认结论。
- 需求真源：`docs/root-cause-to-close/2026-12/progress-2026-12-25-204900.md` 事项 1–9 与 P4 修复记录（文档本身不在本轮审查范围）。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1（low，Tooltip Escape 回归用例未锁住 `closeOnEscape={false}`）— **已关闭**：`TerminalAddPaneButton.tooltip.test.tsx:76-86` 改为 `fireEvent.keyDown(button, { key: 'Escape' })`，事件从按钮沿 target→document→window 冒泡；Tooltip 的 document 监听（`useTooltip.ts:311-324`，仅 `isOpen && closeOnEscape` 时挂载）若被恢复会 `stopPropagation()`，使 `onWindowKeyDown` 收到 0 次，`expect(onWindowKeyDown).toHaveBeenCalledTimes(1)` 变红。删除组件自身 window Escape 监听（`TerminalAddPaneButton.tsx:102-113`，只 `setHoverDir(null)`、不 preventDefault/stopPropagation）则该断言通过但 tooltip 不关闭，`waitFor` 断言 `tip === null || data-state === 'closed'` 变红；两侧修复都被覆盖。断言与测试标题「tooltip 关闭，window 监听仍收到未阻止的 Escape」一致（含 `defaultPrevented === false`）。主代理已在隔离副本补 `adlo/node_modules` junction 后实跑：基线 `1 passed`；删 `closeOnEscape={false}` 得 `AssertionError: expected "spy" to be called 1 times, but got 0 times`（记录于进度 259 行与 `tests-ack-r1-rev3.md:15`）。
- F2（low，`useTerminalView.ts` 注释仍写旧 rect 模型）— **已关闭**：`useTerminalView.ts:23` 已改为「先按方向切分布局树并预分配 paneId（自由模式同步切 freeRects），再建窗格与 PTY」；`:45-51` Hook 头注释已改为「布局 Hook 的接线 + 四向分屏（先由布局 Hook 按方向切分 tree 并预分配 paneId，自由模式同步切 freeRects，再经 PTY 生命周期创建窗格与 shell）+ 交换位置（store 顺序与布局 tree/freeRects 同步交换）」，与当前 `mode + tree + freeRects` 模型及 `splitPane`/`swapPaneRects` 行为一致；grep 确认该文件无旧 rect 语义残留。

## 新增发现

- 无。本轮变化仅限上述两处修复，未引入行为变更或回归；`closeOnEscape` 默认 `true` 使其余 Tooltip 调用方行为不变。

## 记录不修

- 流程/工具观察（非 terminal-ui scope，沿用 rev2 记录）：`review:red-proof` 隔离副本缺 `adlo/node_modules` junction 时前端用例在收集阶段失败却被判 `red=true`；本轮主代理已用临时 junction 绕行并复核真实断言 RED，脚本本身未改，必要时另行修复。
- 上轮 `记录不修` 项保持：`TerminalPaneGrid.tsx` 的 `useRevealScrollbar` 对象依赖无效但无功能缺陷；`TerminalPaneGrid.tsx`/`TerminalLayoutCard.tsx` 的 `?? autoRectForIndex(...)` 冗余兜底；拖拽对调后撤回需进入交换模式点「撤回」的既有边界；`useTerminalView` 的 `swapPaneRects` 命名沿用不改。
- 文档/ADR/GLOSSARY 类漂移（`docs/operations/ui-manual/rightpanel/tools/terminal.md`、进度文件、`docs/architecture/features/terminal.md`、`GLOSSARY.md` 等）按 P5 同步，不在本轮需修复项。
- 验证说明：本轮未运行测试或任何服务器/浏览器，无端口占用；基于源码推演与主代理记录的红证/基线结果确认；未修改源码或配置，仅填写本报告。

## 结论

- 需修复项：0
- critical/high/medium/low：0 / 0 / 0 / 0
