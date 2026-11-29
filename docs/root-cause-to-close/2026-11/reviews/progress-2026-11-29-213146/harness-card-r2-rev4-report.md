# harness-card — R2 rev4 定向复审报告

## 范围

- scope：`harness-card`（manifest-rev4 归属本 scope 的 21 个文件）；本轮只核对 rev3 R2 主表 2 条 low 的关闭与回归/类型影响。
- 只读审查：未改源码/配置/测试；未运行 git、测试、门禁；未启动服务（无端口）。
- 证据：`useHarnessVersionTaskPoll.ts:1,30-77`、`useHarnessVersionData.ts:73-77,255-279`、`harnessVersionOps.ts:11`、`ChannelRow.tsx:17`，以及全仓 `clearTask` / `HarnessChannelInfo` / `HarnessVersionOpsSnapshot` 检索。

## 上轮问题关闭情况

1. **R1 已零问题**（`harness-card-r1-rev3-report.md` 结论为零），本轮不重复 R1 结论。
2. **rev3 R2-F1（`clearTask` 死返回）— 已关闭。** `useHarnessVersionTaskPoll.ts:1` 的 React 导入只剩 `useEffect, useSyncExternalStore`；返回值为 `{ hasLiveTask, shownTask, stageText, cancelLabel }`（`:77`），`useCallback` 包装与 `clearTask` 均已删除。全仓 `clearTask` 仅剩 `ops.clearTask` 的三处调用（`useHarnessVersionTaskPoll.ts:43`、`useHarnessVersionData.ts:137,180`）与 store 方法定义（`harnessVersionOps.ts:124`），无任何地方读取 hook 的 `clearTask`。
3. **rev3 R2-F2（未用类型导出）— 已关闭。** `harnessVersionOps.ts:11` 的 `HarnessVersionOpsSnapshot` 与 `ChannelRow.tsx:17` 的 `HarnessChannelInfo` 均已改为模块内 `interface`（无 `export`）；全仓检索显示两者只在本文件内被引用（`harnessVersionOps.ts:22,31,32,39,49`；`ChannelRow.tsx:40,299`），测试与 dsh/opencode 适配器均未 import。
4. **回归 / 类型检查**：无。
   - `HarnessVersionOpsStore` 的 `getSnapshot` / `publish` / `state` / `cache` 仍以该局部类型标注，`useHarnessVersionData` 通过 `ReturnType<typeof getHarnessVersionOpsStore>` 推导 `OpsStore`，`useSyncExternalStore(ops.subscribe, ops.getSnapshot)` 的返回类型不受导出可见性影响；
   - hook 返回类型的缩减对唯一消费方 `useHarnessVersionData` 无影响：它只取 `task.hasLiveTask/shownTask/stageText/cancelLabel`（`:273-276`），未引用 `clearTask`；
   - `useHarnessVersionTaskPoll` 的 JSDoc（`:23-29`）只描述轮询与跨卸载恢复，未提及 `clearTask`，无注释漂移；
   - 本轮生产文件仅删字段 / 去 `export`，未触及 busy/代际/回收/行内错误逻辑。

## 新增发现

无。

## 记录不修

- rev3 R2「记录不修」四项（`state`/`cache` 恒等冗余、`ChannelRow.tsx:111,161` 非列表项 `key`、`compareHarnessVersions` 测试缝导出、R1 存量注释/不可达分支）维持原判断，本轮不重开。
- scope 内仍无 `console.*` 调试日志、TODO/FIXME、兼容层或过渡残留（沿用 rev3 检索结论，本轮改动不涉及这些区域）。

## 结论

- 需修复项：0
- 本轮零问题：rev3 R2 的 2 条 low 均已按建议关闭，未引入回归或类型问题。
