## 范围

- scope：terminal-layout
- phase：r1
- rev：2
- files（20）：`features/terminal/TerminalPanel.tsx`、`features/terminal/index.ts`、`features/terminal/terminalPaneActions.ts`、`features/terminal/terminalPaneLayout.ts`、`features/terminal/terminalPtyRuntime.ts`、`features/terminal/useTerminalPaneActions.ts`、`features/terminal/useTerminalPaneController.ts`、`features/terminal/useTerminalPaneLayout.ts`、`features/terminal/useTerminalPanel.ts`、`features/terminal/useTerminalSplitShortcuts.ts`、`features/terminal/__tests__/*`（6 个：TerminalPanel、terminalPaneActions、terminalPaneLayout、terminalPtyRuntimeSingleton、useTerminalPaneLayout、useTerminalSplitShortcuts）、`stores/persisted/__tests__/pruneWiring.test.ts`、`stores/slices/terminalSlice.ts`、`stores/slices/terminalSliceTypes.ts`、`stores/slices/__tests__/terminalSlice.test.ts`
- 需求真源：`docs/root-cause-to-close/2026-12/progress-2026-12-25-204900.md` 事项 1–9 + P4 修复日志（docs 本身留 P5）。
- 快照：`.review-diffs/manifest-r1-rev2.md`（base `4191d4471`）；本轮逐文件读完整 diff，并核对工作区最终源码。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1（null 占位叶侧拖拽 ratio 可落 1/0 导致落盘被 `readTree` 拒绝）— **已关闭**。`terminalPaneLayout.ts:73-75,637-674` 引入 `RATIO_MIN = 1e-4`，`dragTreeDivider` 的夹取区间改为 `[RATIO_MIN, 1 - RATIO_MIN]`（`low`/`high` 初始即受限，null 占位侧仍受 1e-4 保护），`round6` 后 ratio 严格落在 `(0,1)`、能通过 `readTree`。回归用例 `terminalPaneLayout.test.ts`「dragTreeDivider keeps ratio strictly inside (0,1) when one side is a null placeholder leaf」以默认 3 窗格末行占位叶拖到极右，断言 `0.99 < ratio < 1` 且 `normalizePaneLayout` 保留原树/比例——删掉 `RATIO_MIN` 夹取会回到 ratio=1 被 `readTree` 回退自动网格而变红。
- F2（面板内输入框未排除于四向快捷键）— **已关闭**。`useTerminalSplitShortcuts.ts:15-29,36-57` 新增 `isEditableShortcutTarget`：`input, select, textarea, [contenteditable="true"], .cm-editor` 命中返回 null/不拦截，终端隐藏 IME textarea 通过 `[data-terminal-input="true"]` 先行放行（已核对 `TerminalView.tsx:2127-2130` 实际渲染 `data-terminal-input="true"`）；与仓库既有 `useFilesPanelShortcuts.ts:23-28` 口径一致。`useTerminalSplitShortcuts.test.ts` 覆盖 6 类目标 + 终端隐藏 textarea 放行；`TerminalPanel.test.tsx` 在面板内追加 `.adl-layout-card__label-input` 断言不触发 `splitPane`，保留面板外不触发断言。删掉 `isEditableShortcutTarget` 分支后 input 用例会返回 `'up'` 而变红。
- F3（`terminalSlice.ts:251` 及其它旧 `rect`/行主序/旧式措辞注释漂移）— **已关闭**。`terminalSlice.ts:251` 改为「新窗格紧跟活动窗格插入；布局树中的位置由 splitPane 写入对应叶」；`useTerminalPanel.ts:42,49,52,66`、`useTerminalPaneActions.ts:21-26`、`terminalSliceTypes.ts:74-77`、`terminalPaneLayout.ts:5-16,204`、`useTerminalPaneLayout.ts:199-205` 均已改为 tree/freeRects 当前语义，`defaultPaneLayout` 不再称「旧式」，落盘条件限定为已有存储变化或窗格集合变化；全 scope 回扫 `rect`/`行主序`/`旧式`/`按此顺序` 仅剩合法的 `freeRects`/旧版迁移说明（`terminalPaneLayout.ts:14,168` 描述旧格式迁移），无残留旧模型注释。
- F4（运行时 paneId/tabId 普通对象索引命中原型链）— **已关闭**。`terminalPaneLayout.ts:89-102,740-751,807-831,839-876,893-897` 用 `ownGet`/`ownSet`（`Object.hasOwn` + `Object.defineProperty` 可枚举自有属性）覆盖 `deriveTreeRects`/`layoutRects`/`readRects`/`normalizePaneLayout`/`normalizePaneLayoutMap`/`loadForTab`；`saveForTab` 的 `{ ...readAll(), [tabId]: layout }` 为计算属性计数（JSON 往返保留自有 `__proto__`）。`useTerminalPaneLayout.ts:98-111,165-197,401-404,456-460,495-499,517-523` 同样走 `ownGetRect`/`ownSetRect`，自由拖拽/分屏/交换写键为对象字面量计算属性（CreateDataProperty，不触发 proto setter）。`terminalPaneLayout.test.ts` 新增用例以 `constructor` / `__proto__` 作 paneId 与 tabId，覆盖 `deriveTreeRects`、`layoutRects` 回退、`normalizePaneLayout`（JSON.parse 原始 freeRects）、`normalizePaneLayoutMap` 与 store 存取，并断言原型未变、自有键存在；删掉 `ownGet`/`ownSet` 后 `constructor` 命中 `Object` 构造函数 / `__proto__` 触发 setter，用例变红。scope 内其余动态索引均为预存 `terminalTabsById[tabId]`（tabId 由内部生成，非本轮新增记录）。
- F5（卸载清理用例只断言 store、无效保护）— **已关闭**。`useTerminalPaneLayout.test.ts:1020-1066` 重写：先 `flushRaf()` 断言预览已作用到 DOM（窗格 `a` width 58%、窗格 `b`/root/child 分隔线 left 58%、child width 42%），`h.unmount()` 后断言所有内联几何还原为基准（52% / 52% / 48%），再 `flushRaf()` 断言不再被排队帧覆写，store 树保持 `THREE_TREE`。`useTerminalPaneLayout.ts:253-259` 卸载 effect 遍历 `activeDragsRef` 调用 `teardown` → `stop()` 取消帧并 `preview(baseTree)` 还原；删除该卸载 effect 时上述还原断言（52%）会变红。ack 第 94 行与实际断言相符。
- F6（`handleCreatePane` 预设 paneId/返回值/插入位置无运行时测试）— **已关闭**。`terminalPtyRuntime.ts:471-489` 第三参 `paneId` 透传并返回 `createdPaneId`（重复 id/无 tab 返回 `undefined`）；`terminalPtyRuntimeSingleton.test.ts:161-183` 新增用例断言：`handleCreatePane(tabId,'bash','preset-pane')` 返回 `'preset-pane'`、新窗格插在活动窗格（`firstId`）之后 `[firstId,'preset-pane',secondId]`、`activePaneId` 落到新窗格、profile 为 `'bash'`、`sessionId` 真实创建且 `createSpy` 仅 1 次；重复预设 id 返回 `undefined`、窗格列表不变、不再创建 PTY。删掉第三参透传或返回值后该用例变红。

## 新增发现

- 无。上轮 6 项均已验证关闭；本轮修复未引入回归或新的契约问题。

## 记录不修

- 文档同步：`docs/operations/ui-manual/rightpanel/tools/terminal.md`、`docs/root-cause-to-close/2026-12/progress-2026-12-25-204900.md`、`docs/architecture/features/terminal.md`、`docs/architecture/core/system-overview.md` 及 `GLOSSARY.md` 终端布局词条（tree/freeRects、恢复自动布局保拓扑均分）属 P5 同步范围。
- 可选清理：`ownGet`/`ownSet` 与 `ownGetRect`/`ownSetRect` 两个模块各有一份等价小助手（`terminalPaneLayout.ts:89-102`、`useTerminalPaneLayout.ts:98-111`），属纯风格/复用优化，不影响正确性。
- `normalizePaneLayoutMap` 的 rect-only 过渡分支仍保留（`terminalPaneLayout.ts:837,867-873`），沿用上轮「记录不修」理由。
- 预存运行时索引 `terminalTabsById[tabId]` / `snapshot[tabId]`（`terminalPtyRuntime.ts:210`、`terminalSlice.ts:59,242,303` 等）非本轮新增记录，本轮 F4 修复范围外，已核实不动。
- 本 scope 无 CSS 改动（`terminal-panel.css` 属 terminal-ui scope），不重复核定计算样式。

## 结论

- 需修复项：0
- critical/high/medium/low：0 / 0 / 0 / 0。

<!-- 返回前运行：pnpm --dir adlo run review:report -- check <本文件>（退出码 0 才算完成） -->
