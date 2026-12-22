## 范围

- scope：stores-editor
- phase：r1
- rev：3
- 审查文件：manifest `### stores-editor` 归属的 15 个文件（StoreState / editorSlice / editorActions / editorActionsHelpers / gitSnapshotActions / workspaceActions / cacheHelpers / editorDirtyPathsSync / editorSelectors / workspacePaths 及其测试）。逐文件比对 rev2 与 rev3 快照：本 scope 仅 `editorActions.ts` 的 diff 有变化（JSDoc 一处措辞），其余 14 个文件与 rev2 逐字节相同，沿用 rev2 完整快照审查结论。
- 未运行测试套件；测试有效性用删除性推演（读用例 + 读实现）判断。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1：已关闭。`adlo/frontend/src/app/stores/actions/editorActions.ts:100-104` 的 JSDoc 已收紧为「只按预览自身归属工作区（含精确 workspacePath）重开；归属缺失/不在 recentWorkspaces/不属于本次保存目标工作区时不动预览」，与实现一致：`previewWsId` 缺失或 `previewWsId !== targetWorkspaceId` 直接返回（121-124），非当前工作区时按 `recentWorkspaces.find(w => w.id === previewWsId)` 查找、查不到返回（125-130），当前工作区走 `openChangePreview`（131-134），其余优先 `selectedChangePreviewWorkspacePath ?? previewWs?.rootPath ?? previewWs?.path`（135-140）。不再出现与 `recentWorkspaces` 查找口径不符的「不在侧栏」承诺；修改仅涉及注释，未改变控制流，未引入回归。
- 附：`tests-ack-r1-rev3.md:41` 的归因已按 rev2 备注修正为「删掉外层与内层两层归属守卫后用例变红（单删一层由另一层兜底；外层守卫单独由『路径不在当前快照』用例保护）」，与 `gitSnapshotActions.ts:288-290`、`103-105` 及 `gitSnapshotActions.test.ts:581/608/642` 三格用例一致。

## 新增发现

- 无。

## 记录不修

- `editorSelectors.ts:32-41` 的缺省工作区回退仍无单测覆盖（删掉 `?? state.appInfo?.currentWorkspace?.id` 不会让任何用例变红）；该选择器当前全仓零消费方，属可选补测建议。
- `saveFile` 同路径与 `postMutationRefresh` 可能重复刷新预览，属可选优化，沿用既有记录不修。
- `refreshOpenPreviewIfSelected` 对当前工作区分支（`isCurrent`）不要求该工作区出现在 `recentWorkspaces`，属合理的边界兜底，与 JSDoc 的主语义（非当前工作区需命中 recentWorkspaces）不冲突。

## 结论

- 需修复项：0
- critical/high/medium/low：0/0/0/0
