## 范围

- scope：stores-editor
- phase：r2
- rev：2
- 归属文件：manifest `### stores-editor` 的 15 个文件（StoreState / editorActions / editorActionsHelpers / gitSnapshotActions / workspaceActions / cacheHelpers / editorDirtyPathsSync / editorSelectors / editorSlice / workspacePaths 及 4 个 actions 测试、workspacePaths.test）。
- 本轮变更文件：`editorSelectors.ts`、`workspacePaths.ts`、`workspacePaths.test.ts`、`editorActions.ts`、`gitSnapshotActions.ts`。复审重点：逐条核验 R2 rev1 的 F1–F3 关闭情况，并检查修复是否引入回归、注释/注解漂移或新死代码。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1（删 `isFileDirty`/`useIsFileDirty` 死代码）：**已关闭**。`editorSelectors.ts` 已移除这两个方法及 `scopedFileKey` import，其余选择器仍正常使用 `useShallow`/`useAppStore`；全 `adlo/` 检索 `isFileDirty|useIsFileDirty` 零命中，无残留 re-export/测试/注释引用。
- F2（补 `mergeDirtyEditorPaths` false 移除与去重测试）：**已关闭**。`workspacePaths.test.ts:94-103` 新增两条用例：`isDirty=false` 仅移除 `ws-1:a.ts` 并保留 `ws-2:a.ts`，重复 `isDirty=true` 仍返回单条 `ws-1:a.ts`。对照实现 `workspacePaths.ts:39-57`：删掉 `set.delete(key)` 或改回直接追加都会让对应用例变红，用例名与断言一致，非空断言。
- F3（抽 `findWorkspaceIdByPathOrRoot` + 修注释/@writes）：**已关闭**。
  1. `workspacePaths.ts:132-138` 新增 `findWorkspaceIdByPathOrRoot`（`path` 或 `rootPath` 精确匹配），`editorActions.ts:916`（`openChangePreviewForWorkspace`）、`editorActions.ts:937`（`prefetchChangePreviewForWorkspace`）、`gitSnapshotActions.ts:122`（`refreshSelectedChangePreviewForWorkspace`）三处共用，预取缓存键与打开缓存键同口径；helper 单测覆盖 path、rootPath 与未命中（`workspacePaths.test.ts:105-113`）。
  2. `gitSnapshotActions.ts:120-121` 注释已改为「按 path 或 rootPath 反查 id」，与下方实现一致；`invalidateCachedChangePreview` 与 `openChangePreviewForWorkspace` 在同一同步段使用同一 `recentWorkspaces` 和同一 helper 推导键，注释所称「查不到时两者同为 `global:` 键」成立。
  3. `editorActions.ts:101-105` JSDoc 已收紧为「归属缺失/非当前工作区且不在 recentWorkspaces/不属于本次保存目标工作区时不动预览」，与 `refreshOpenPreviewIfSelected` 实现（`previewWsId` 缺失早退；`!isCurrent && !previewWs` 早退；`previewWsId !== targetWorkspaceId` 早退）逐条对应。
  4. 三处 `@writes`（`editorActions.ts:892`、`editorActions.ts:910`、`gitSnapshotActions.ts:214`）均已补 `editorSlice.selectedChangePreviewWorkspacePath`；`openChangePreviewGeneric` 四个分支均写该字段，`clearedChangePreviewState` 也清该字段，注解与实际写入一致。
- 回归检查：F1–F3 修改无行为回归；`workspacePaths.ts` 其他 helper、`editorSlice`/`StoreState` 字段、`editorActionsHelpers.ts` 未被本轮改动破坏；`findWorkspaceIdByPathOrRoot` 为生产消费（3 处调用），不是死导出。

## 新增发现

- 无。

## 记录不修

- 可选简化（category: 优化，不改变行为/事实）：`gitSnapshotActions.ts:140` 的 `applyGitOperation` 仍手写 `w.path === workspacePath || w.rootPath === workspacePath`，可复用 `findWorkspaceIdByPathOrRoot`；`workspacePaths.ts:49,64` 仍手写作用域键拼接，可用 `scopedFileKey`；`dirtyEditorPathsForWorkspace` 仅同文件与测试使用，可去掉 `export`。均为等价措辞/去重，不占需修复项。
- 可选测试加固（category: 设计）：`prefetchChangePreviewForWorkspace` 现经共享 helper 支持 rootPath 匹配，helper 本身有 path/rootPath 单测，但 prefetch 侧无独立 rootPath 用例（把 prefetch 改回 path-only 不会令现有用例变红）；属可选补充，当前实现与 `openChangePreviewForWorkspace` 已共用同一 helper，无行为缺陷。
- 预存零引用模块（非本轮改动）：`editorSelectors.ts` 剩余导出仅被 `stores/selectors.ts:17` 再导出转发，整模块无消费方（R2 rev1 已记录并留待主代理评估）；其余 `workspacePaths.test.ts`/actions 测试不需因此改动。
- `gitSnapshotActions.ts` 的 `@reads` 未列 `selectedChangePreviewWorkspaceId`/`selectedChangePreviewWorkspacePath`/`recentWorkspaces`，属既有注解粒度问题（非本轮引入），不影响行为。
- 文档类漂移（进度文件/ADR/GLOSSARY 等）不在 R1/R2 范围，留 P5 处理。

## 结论

- 需修复项：0
- critical/high/medium/low：critical 0 / high 0 / medium 0 / low 0
