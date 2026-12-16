## 范围

- scope：workspace-cache
- phase：r2
- rev：2
- owner 文件：`adlo/frontend/src/app/stores/actions/generalActions.ts`、`adlo/frontend/src/app/stores/actions/generalActions.test.ts`
- 本轮只依据 `r2-rev2` 快照 diff 与工作区源码复审；对比 `r2-rev1` 快照，本 scope 仅有 `generalActions.ts` 三处注释改动（F1/F2/F3 修复），`generalActions.test.ts` 快照 diff 与 rev1 一致（未改动）；未运行 git diff/log/show，未修改源码/配置，未运行测试或门禁。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1（loading 前置说明）已关闭：`generalActions.ts:427-429` 已改为「快照无 stale 语义：仅无快照时提前置 changes-loading（防 loadBatch 进行中触发重复加载）；已有快照保留旧数据静默刷新，不点亮 loading；树 loading 见下，不再提前置位」。与 `:430-441` 实现一致——仅 `gitSnapshots[w.id] === undefined` 时 `accumulateBatch(..., 'workspaceChangesTreeLoading', w.id, true)`，空批次不 `set`；已有快照时该 loading 在本批次中不会被置 `true`（`:521` 仅统一置 `false`）。内层注释 `:433-434` 亦相符。
- F2（staleCapturedAt 限定）已关闭：`generalActions.ts:443-446` 已改为「正常落库或保留原缓存的 fromCache:true 行记入 staleCapturedAt（在途被改写而跳过的行不登记，见下）；其 workspaceTreeLoading 不置 true（守卫靠已落库的 hasData 生效，无需 loading 占位）」。与 `:458-474` 一致：两类 `continue` 分支（开始时无树但当前已有树 `:463-466`；开始时已有树但在途被改写 `:468-471`）均先于 `:473` 的 `staleCapturedAt.set`，不登记；`workspaceTreeLoading` 对 stale 行既不进 `nonStaleItems`（`:481`），置位路径又有 `workspaceTrees[w.id] === undefined` 守卫（`:487`），不会置 `true`；二次 diff 校验 `:510` 的 `!staleCapturedAt.has(id)` 注释仍一致。
- F3（可见工作区刷新范围）已关闭：`generalActions.ts:625-626` 已改为「其余可见工作区由后续 loadBatch 原地刷新数据（不可用工作区的保留缓存待恢复可见后刷新）」。核对：`visibleWorkspaces` 定义在 `:293-295`（`!removedFromSidebar && available`）；`computeLoadPhases` 把全部 `visibleWorkspaces` 分入 priority/deferred/natural（未配置的归入 natural），`:594-619` 三阶段均调 `loadBatch`；`available=false` 的未移除工作区不在输入中，内存 `workspaceTrees` 不被清空（`set` 已不再覆盖 `workspaceTrees`，`applyWorkspacePrune` 不清内存树），其恢复可用只能经 `bootstrap` 的 `listRecent` 新清单进入可见集并随后被级联 `loadBatch` 覆盖；已移除工作区由 `removeWorkspaceFromSidebar` 调用 `cleanupRemovedWorkspaceTree`（`browserCleanupActions.ts:24-71,100`）从 `workspaceTrees` 剔除。注释与实现一致。

## 新增发现

- 无。本轮仅三处注释措辞修改且均与最终代码逐句相符；无代码行为变更，未引入回归、契约错误或新的注释漂移。

## 记录不修

- `generalActions.ts:625-626`「由后续 loadBatch 原地刷新数据」：若后续请求返回 `fromCache:true` 且未过期，首包仅保留原缓存而不覆盖写入，真正的新鲜落库靠过期后的静默校准；措辞沿用 rev1 且「刷新」可涵盖请求/校准流程，不属本轮修复引入的新漂移，不列主表。
- 上轮已记录项维持原判：`generalActions.ts:625-630` 分支内 `dirtyEditorPaths: []` 覆盖字段冗余（纯风格，可选）；第 ④ 分支（开始有树 + 在途改写）无独立用例（可选测试增强，核心 F1/F2 回归用例的删除性推演已在 rev1 核对且本轮代码未变）；进度文件 `docs/root-cause-to-close/2026-12/progress-2026-12-16-100804.md` 措辞留 P5。
- 未运行测试：本轮 scope 仅注释改动，无行为变化，无需实跑单个测试文件。

## 结论

- 需修复项：0
- critical/high/medium/low：0 / 0 / 0 / 0
