## 范围

- scope：workspace-cache
- phase：r1
- rev：2
- 文件：`adlo/frontend/src/app/stores/actions/generalActions.ts`、`adlo/frontend/src/app/stores/actions/generalActions.test.ts`（仅本轮 rev2 快照 diff 与工作区源码只读核对；其他 scope 文件仅作上下文引用）。
- 未运行任何测试/门禁（全部结论来自源码静态推演与删除性推演，无需单跑用例）。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭）

- **F1（重复 bootstrap 的 stale-first seq 守卫与 TTL 校准）— 已关闭**
  - 源码：`generalActions.ts:376-381` 在 `resolveCalibrationOptions()` 之后、发请求前记录 `workspaceTreesAtStart`；`:459-471` 按「开始时无树 / 开始时有树未变 / 开始时有树被改写」三分支处理：无树且落盘前出现树 → 跳过；无树且当前无树 → 写入 stale 首包；有树且引用未变 → 不覆写旧树但登记 `staleCapturedAt`（保留 TTL 过期后的静默校准）；有树且引用变化 → 跳过且不登记校准。旧逻辑「已有树直接 `continue`」导致的缓存命中不校准问题已消除。
  - 竞态覆盖：`workspaceTreesAtStart` 为开始时已有树但请求在途被改写的场景提供了明确分支（`:466-469`，`currentTree !== treeAtStart` 时 `continue`，既不覆盖在途新鲜树，也不把本次 stale 计入校准），且与「无树在途写入」（`:461-464`）用不同路径区分，不会把保留缓存误判为在途写入。
  - 测试：`generalActions.test.ts:990-1010` 预置 `workspaceTrees['ws-1']`、mock 返回 `fromCache:true` 且 `capturedAt = Date.now() - TTL_MS - 60_000`，断言 `mockRefresh` 以 `{silent:true}` 调用一次且最终树为 `FRESH_TREE`。删除性推演：把 `:456-471` 恢复为旧的 `if (get().workspaceTrees[item.id] !== undefined) continue;`（置于 `staleCapturedAt` 登记前），则 `staleCapturedAt` 为空、`mockRefresh` 不会被调用，`waitFor` 超时变红；用例有效。
- **F2（已有缓存不置 loading 的回归保护）— 已关闭**
  - 源码：`generalActions.ts:432-440` 仅在 `gitSnapshots[id] === undefined` 时提前置 `workspaceChangesTreeLoading`；`:483-492` 仅在 `workspaceTrees[id] === undefined` 时置 `workspaceTreeLoading`；空 `loadingBatch` 不再触发多余 `set`。
  - 测试：`generalActions.test.ts:956-988` 预置 `workspaceTrees['ws-1']` 与 `gitSnapshots['ws-1']`，订阅全程断言两个 loading 均不含 `true`、最终均为 `false`。删除性推演：撤掉 `:434` 的 `gitSnapshots` 守卫或 `:485` 的 `workspaceTrees` 守卫任一（恢复无条件置 `true`），订阅者都会收到 `true`，`not.toContain(true)` 变红；用例有效。既有「miss 回退阻塞加载」用例（`:863-887`，未预置树）仍断言 `seen` 含 `true`，无缓存路径未被削弱。
- **F3（`applyWorkspacePrune` 清理承诺注释）— 已关闭**
  - 源码：`generalActions.ts:621-624` 注释已改为「已移除工作区的树缓存由 `cleanupRemovedWorkspaceTree` 清理；其余工作区由后续 `loadBatch` 原地刷新数据」，不再声称由 `applyWorkspacePrune` 清理。核对 `browserCleanupActions.ts:24-71`：`cleanupRemovedWorkspaceTree` 确实从 `workspaceTrees` / `workspaceTreeLoading` / `workspaceTreeErrors` 剔除该工作区键并随后调用 `applyWorkspaceRemoved`，且唯一移除路径 `removeWorkspaceFromSidebar`（`:100`）会调用它；注释与实现相符。
- **F4（旧注释与新 loading 行为矛盾）— 已关闭**
  - 源码：`generalActions.ts:477-478` 已改为「非 stale 行中从未加载过树的工作区置 loading」，与紧邻的新条件注释 `:483-484` 及实现 `:485` 条件一致，不再出现「所有非 stale 行都置 loading」的旧表述。

## 新增发现

- 无。

## 记录不修

- 进度文件 `docs/root-cause-to-close/2026-12/progress-2026-12-16-100804.md:94` 仍写「失效条目仍由 `applyWorkspacePrune` 清理」，属文档范围，留 P5 同步（与 rev1 记录一致）。
- 可选测试增强（非需修复）：`generalActions.ts:466-469` 的「开始已有树 + 请求在途被改写」分支目前没有独立用例，删除该 `else if` 分支现有用例不会变红；核心 F1 校准回归已由 `generalActions.test.ts:990-1010` 保护，F2 在途竞态用例（`:1012-1041`）覆盖无初始树的同类守卫，代码逻辑本身已正确覆盖该竞态。

## 结论

- 需修复项：0
- critical/high/medium/low：0 / 0 / 0 / 0
