## 范围

- scope：terminal-data
- phase：r2
- rev：2
- 审查文件（8）：`adlo/frontend/src/app/stores/slices/terminalSlice.ts`、`terminalSliceTypes.ts`、`stores/persisted/registry.ts`，以及测试 `terminalSlice.test.ts`、`terminalSliceTypes.test.ts`、`terminalComposite.test.ts`、`panelTabSelectors.test.ts`、`useRightPanelViewProps.test.ts`。
- 需求真源核对：事项 4（移除终端标签置顶：store action / isPinned / pinnedAt / 排序分桶 / 旧字段校验）与事项 5（拖拽重排 store 契约：更新 workspaceId/sortOrder 并持久化、保留中心标签与往返后 workspaceId）。
- R2 重点：死代码 / 冗余守卫 / 根因修后多余防御 / 应删日志 / 可清理项；复核注释与实现一致。
- rev 变更范围：与 r2 rev1 快照逐文件哈希比对，8 个文件中仅 `terminalSlice.ts` 有改动（`commitTabs` 注释一行），其余 7 个文件逐字节相同。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1（`terminalSlice.ts:43-47` `commitTabs` 注释写「唯一写盘出口」不实）：**已关闭**。当前 `terminalSlice.ts:43` 注释为「窗格变更路径共用的写盘 helper：落盘 + 重建 `terminalTabsById`。」，不再含「唯一」绝对断言；经核对 `commitTabs` 消费方确为 `applyPaneChange`（`terminalRemovePane` / `terminalUpdatePane` / `terminalSetActivePane` / `terminalReorderPanes` / `terminalSwapPanes`）与 `terminalAddPane`（line 255），均属窗格变更路径，与实现逐句相符。

## 新增发现

- 无。rev2 在 terminal-data scope 仅改动上述一行注释，未引入回归；其余文件与 rev1 一致，无新增死代码、残留 `isPinned` / `pinnedAt` / `terminalTogglePin` 生产字段或 action、无新增调试日志、无失效断言。

### 核对记录（非 finding）

- 死代码 / 残留字段：本 scope 8 个文件内 `isPinned` / `pinnedAt` / `terminalTogglePin` 仅存于 `terminalSlice.test.ts` 的回归断言（`not.toHaveProperty('isPinned'/'pinnedAt')`、`'terminalTogglePin' in get()` 为 false）；`panelTabSelectors.test.ts` / `useRightPanelViewProps.test.ts` 中的 `isPinned: false` 仅属浏览器标签 fixture，浏览器置顶不受本事项影响。
- 冗余守卫：`terminalSlice.ts:360` `terminalReorderTabs` 的 `state.terminalTabs === newOrder` 同引用无操作守卫沿用 rev1 结论（通用 store action 防御，生产链路不触发但无害，保留）。
- 注释与实现一致：`sortTabs` 仅按 `sortOrder` 升序，无置顶分桶；`commitTabs` / `applyPaneChange` 注释与调用关系相符；`registry.ts` 的 `isTerminalTabState` 已无旧字段必填校验，`terminalSliceTypes.ts` 当前 `TerminalTabState` 字段集合与之一致。
- 测试删除性推演：恢复创建时 `isPinned: false` 会使 `not.toHaveProperty('isPinned')` 变红；恢复 `terminalTogglePin` 会使 `'terminalTogglePin' in get()` 变红；删掉 `terminalReorderTabs` 的 `sortOrder: index` 会使新用例 `sortOrder` 断言变红；恢复 `registry.ts` 的 `isPinned` 必填校验会使 `terminalComposite.test.ts` 水合用例变红（`VALID_TAB` 无 `isPinned`）。标题与断言一致。
- 异步 / session-keyed 容器专项：本 scope 改动无新增 `await`、异步落盘或按 session/key 分桶的容器。

## 记录不修

- `terminalSlice.test.ts` 既有用例仍保留 `(get() as unknown as TerminalSlice)` 冗余类型断言（`createMockStore` 已强类型返回，新增两例直接用 `get()`）；沿用 rev1 结论，纯风格清理，可选后续顺手收敛，不进主表。
- 注释漂移类文档（`docs/**`、ADR）与进度文件事实同步留给 P5。

## 结论

- 需修复项：0
- critical/high/medium/low：各 0 / 0 / 0 / 0
