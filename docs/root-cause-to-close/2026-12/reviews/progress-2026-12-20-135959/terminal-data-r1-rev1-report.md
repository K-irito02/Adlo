## 范围

- scope：terminal-data
- phase：r1
- rev：1
- 审查文件（8）：`adlo/frontend/src/app/stores/slices/terminalSlice.ts`、`terminalSliceTypes.ts`、`stores/persisted/registry.ts`，以及测试 `terminalSlice.test.ts`、`terminalSliceTypes.test.ts`、`terminalComposite.test.ts`、`panelTabSelectors.test.ts`、`useRightPanelViewProps.test.ts`。
- 需求真源核对：事项 4（移除终端标签置顶：store action / isPinned / pinnedAt / 排序分桶 / 旧字段校验）与事项 5（拖拽重排 store 契约：更新 workspaceId/sortOrder 并持久化、保留中心标签与往返后 workspaceId）。
- 上下文核对：`persisted/terminalTabs.ts`、`persisted/terminalComposite.ts`、`persisted/parsers.ts`、`features/workspace-terminal/terminalTabDnd.ts`、`useTerminalTabDnd.ts`。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- 无上一轮 finding。

## 新增发现

- 无。

### 核对记录（非 finding）

- Standards / Spec：`TerminalTabState` 已移除 `isPinned` / `pinnedAt`，`terminalSlice` 移除 `terminalTogglePin`、排序分桶与创建时旧字段；`sortTabs` 仅按 `sortOrder` 稳定排序；`terminalReorderTabs` 按传入顺序重编 `sortOrder` 并落盘/重建 `terminalTabsById`。跨文件 grep 确认终端相关源码/测试无残留 `pinnedAt` / `terminalTogglePin` 读取，测试 fixture 的 `isPinned` 均为浏览器标签或工作区条目字段（不属终端置顶）。
- 持久化兼容：`isTerminalTabState` 去掉 `isPinned` 必填校验与当前 `TerminalTabState` 形状一致；`terminalComposite.test.ts` 的 `VALID_TAB` 已切换为无 `isPinned` 当前格式，若恢复旧校验则 `rebuilds terminalTabsById from persisted tabs` 与投影水合用例会变红；未引入旧格式迁移/双解析分支（符合未发布阶段约束）。
- 测试有效性（删除性推演）：恢复创建时 `isPinned: false` 会使 `terminalCreateTab creates a powershell tab by default` 的 `not.toHaveProperty` 断言变红；恢复 `terminalTogglePin` 会使 `'terminalTogglePin' in get()` 变红；`terminalReorderTabs` 若按旧 `sortOrder` 重新排序（而非传入顺序）会使新用例顺序断言变红。用例标题与断言一致。
- 异步 / session-keyed 容器专项：本 scope 改动无新增 `await`、异步落盘或按 session/key 分桶的容器（`terminalReorderTabs` 同步调用 `persistTerminalTabs`）。

## 结论

- 需修复项：0
- critical/high/medium/low：各 0。

<!-- 返回前运行：pnpm --dir adlo run review:report -- check <本文件>（退出码 0 才算完成） -->
