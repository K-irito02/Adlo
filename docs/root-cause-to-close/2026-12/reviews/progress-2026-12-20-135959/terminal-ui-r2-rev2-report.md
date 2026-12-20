## 范围

- scope：terminal-ui
- phase：r2
- rev：2
- 范围依据：`.review-diffs/manifest-r2-rev2.md` 的 terminal-ui Scope ownership（31 个文件），对照需求真源 `docs/root-cause-to-close/2026-12/progress-2026-12-20-135959.md` 事项 4（移除终端标签置顶与旧 HTML5 拖拽 hook）与事项 5（终端标签拖拽重排 / 跨工作区插入放入 / 中心往返保留工作区）。
- 本轮重点（rev1 → rev2 修复核对）：逐项确认 `TerminalPanel` / `useTerminalPanel` / `useTerminalMenus` / `useTerminalShellManagement` / `useTerminalPaneController` / `useTerminalContextMenu` / `TerminalContextMenu` / `index.ts` 与 `TerminalContextMenu.test.tsx` 的改动；核实第二套未接线右键菜单路径整条删除、`ContextMenuState` 单一导出源与类型无死引用，且 `WorkspaceTerminalEntry` 的真实右键菜单路径（`useTerminalContextMenu` → `TerminalTabBar.onContextMenu` → `TerminalContextMenu`）完整。
- Spec 轴：事项 4/5 的实现与既有测试接缝保持完整；`WorkspaceTerminalEntry.tsx:134-141` 自建 `useTerminalContextMenu(tabs, onDoubleClick, onCloseTab)`、`:341` 传 `handleContextMenu`、`:370-376` 渲染 `TerminalContextMenu`（无 `onTogglePin`），真实路径未被删除；三动作项与「在中心显示」菜单顺序断言一致。
- Standards 轴：已核对 `review-judgements.md` 判断项（本轮未见越权、分层、单端、i18n、面板计数等问题）、`dev-rules.md` 与注释逐句对照；全仓无 `menuHandlers` / `handleTogglePin` / `handleRenameFromMenu` / `handleDeleteFromMenu` / `handleOpenInCenterFromMenu` / `closeContextMenu` / `useTerminalDragDrop` / `dragHandlers` 的终端侧残留（浏览器标签置顶与本项无关，保留）。
- 只读审查：未修改源码/配置，未运行 git diff/log/show，未运行测试套件；未启动 dev server / 浏览器 / 无端口占用。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1（第二套未接线右键菜单死路径）：**已关闭**。`TerminalPanel.tsx` 已删除 `TerminalContextMenu` 导入、`contextMenu`/菜单动作解构与文件末尾的 `<TerminalContextMenu .../>` 渲染（当前 452 行止于面板根 `</div>`）；`useTerminalPanel.ts` 已删除 `ContextMenuState` 双份定义、`terminalState.contextMenu`、`handleRenameFromMenu/handleDeleteFromMenu/handleOpenInCenterFromMenu/closeContextMenu`、`handleTogglePin`、`menuHandlers` 及 `dragHandlers`/`isDragging`/`dragOverTabId`；`useTerminalMenus.ts` 不再引用 `useTerminalContextMenu` / `terminalSelectors`，`useTerminalMenus()` 无参且返回项只剩实际消费的菜单状态与项；`useTerminalShellManagement()` 无参并委托 `useTerminalMenus()`；`useTerminalPaneController.ts:26` 同步改为无参调用；`ContextMenuState` 现仅在 `useTerminalContextMenu.ts:5-10` 单处定义，`TerminalContextMenu.tsx:4`、`TerminalContextMenu.test.tsx:6`、`index.ts:8` 均从 `useTerminalContextMenu` 导入/导出。全仓 grep 确认 `menuHandlers`、`handleRenameFromMenu` 等零残留，`useTerminalPanel` 仅被 `TerminalPanel.tsx:50` 消费、`useTerminalMenus`/`useTerminalShellManagement` 仅经 `useTerminalPaneController` 单链调用，无死引用。
- F2（`useTerminalPaneController.ts:14` 注释仍称面板拥有拖拽）：**已关闭**。注释改为「面板继续叠加自己专有的视口与导航逻辑（标签拖拽在外层的 `MultiWorkspaceTerminal`）」，与 `useTerminalPanel.ts` 仅组合 `useTerminalPaneController`/`useTerminalViewport`、拖拽由 `MultiWorkspaceTerminal` 经 `useTerminalTabDnd` 承担的现状一致；`useTerminalShellManagement.ts:10` 同步收窄为「终端菜单 / Shell 菜单状态与项」。
- F3（`TerminalContextMenu.test.tsx` 标题承诺「不含置顶」但缺断言）：**已关闭**。用例改为「菜单打开时渲染三个动作项（重命名 / 在中心显示 / 删除）且不含置顶」，断言 `getAllByRole('button')` 文案数组精确等于 `['rename', 'centerTabShowInCenter', 'delete']`（`mockT` 回显键名，恢复置顶项会多出 `'pin'`/`'unpin'` 并使数组不等）并点击第三项断言 `onDelete` 调用一次；其余用例索引同步为 `[0]` 重命名 / `[1]` 在中心显示，与三动作顺序一致。
- R1 rev1 F1（`useTerminalTabDnd` 注释与 `.has()` 用途）：**无回退**。`useTerminalTabDnd.ts:69-72` 仍为 `Set<string>` 及「只用于校验命中的拖拽/目标标签仍是当前渲染的面板标签」注释，`:95`/`:154` 使用 `.has()`。
- R1 rev1 F2（独立目录 `__independent__ → ''` DOM 映射缺公共入口回归）：**无回退**。`useTerminalTabDnd.test.tsx:258-282`「拖入独立终端目录：DOM 映射为空 workspaceId 并归入独立目录」仍在，断言 store `workspaceId === ''` 与 DOM 归入 `__independent__` 条目；`terminalWorkspaceIds.ts:2-6` 映射保持。

## 新增发现

- 无。本轮 rev2 修复未引入回归或契约错误：`WorkspaceTerminalEntry` 的右键菜单调用参数 `(tabs, onDoubleClick, onCloseTab)` 与 `useTerminalContextMenu` 新签名匹配，`TerminalTabBar.onContextMenu` 的 `(e, tabId)` 签名亦匹配；`useTerminalView.ts:75` 从 `shell` 仅取仍保留的菜单字段，中心视图不受面板侧收缩影响；`TerminalContextMenu.test.tsx` 补强断言后标题与断言逐项对应。

## 记录不修

- 纯风格（可选）：`MultiWorkspaceTerminal.tsx:33` 仍保留 `const INDEPENDENT_WORKSPACE_ID = TERMINAL_INDEPENDENT_WORKSPACE_ID;` 本地短别名（rev1 已记录）；不影响行为与事实。
- 文档 / ADR 同步留 P5：进度文件、UI/架构文档与 `.agents`/`.opencode`/`.trae` 技能镜像等文档类事实由 P5 统一同步，不列入需修复项。

## 结论

- 需修复项：0
- critical/high/medium/low：0 / 0 / 0 / 0
