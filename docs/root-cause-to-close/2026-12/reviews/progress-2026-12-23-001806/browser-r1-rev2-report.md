## 范围

- scope：browser
- phase：r1
- rev：2
- 审查文件（owner scope）：`adlo/frontend/src/app/stores/actions/browserCleanupActions.ts`、`adlo/frontend/src/app/stores/actions/__tests__/browserCleanupRemove.test.ts`、`adlo/frontend/src/app/stores/slices/browserTabsSlice.ts`、`adlo/frontend/src/app/stores/slices/__tests__/browserTabsSlice.test.ts`
- 只读上下文：`stores/persisted/persist.ts`、`stores/storageHelpers.ts`、`stores/editorDirtyPathsSync.ts`、`utils/workspacePaths.ts`、`stores/persisted/composite.ts`、`.review-diffs/browser-r1-rev1-report.md`、`.review-diffs/tests-ack-r1-rev2.md`
- 未运行测试套件；本轮测试有效性按去抖写盘调度链与 store 调用链做删除性推演。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1（medium，`browserTabsSlice.test.ts` 音频状态用例空断言）— 已关闭。用例在断言前调用 `flushCrossSliceWrites()`（第 19、30 行），并在开始时 flush + `localStorage.clear()` 隔离残留；`persist` 经 `scheduleCrossSliceWrite` 走 50ms 去抖的共享 writer，`flushCrossSliceWrites()` 同步落盘全部 pending。删除性推演：恢复旧代码 `if (isMuted !== undefined) persist('adl:browser.tabs', nextTabs)` 后，调用 `browserUpdateTabAudioState('tab-1', true, true)` 会调度写入，`flushCrossSliceWrites()` 落盘后 `localStorage.getItem('adl:browser.tabs')` 非 null，第 35 行断言变红。`tests-ack-r1-rev2.md` 第 43 行说明与实现一致。
- F2（medium，`removeWorkspaceFromSidebar` 的脏键清理分支无回归测试）— 已关闭。`browserCleanupRemove.test.ts` 新增用例先 `store.setState({ dirtyEditorPaths: ['ws-2:a.txt', 'ws-1:b.txt'] })`（`appInfo.currentWorkspace.id = 'ws-1'`），stub `workspace.setEditorDirtyPaths`，调用 `removeWorkspaceFromSidebar('ws-2')` 后断言内存仅剩 `['ws-1:b.txt']` 且桥收到 `['b.txt']`（`syncEditorDirtyPathsToServer` → `dirtyEditorPathsForServer` 只取当前工作区 `ws-1` 的相对路径）。删除性推演：删去 `browserCleanupActions.ts:97-105` 的 `set` 分支，内存仍为两条（第一条断言变红）；仅删 `syncEditorDirtyPathsToServer(state, nextDirty)`，桥未被调用（第二条断言变红）。
- F3（low，`removeWorkspaceFromSidebar` JSDoc 未随实现更新）— 已关闭。`browserCleanupActions.ts:78-81` 的 `@reads` 已补 `editorSlice.dirtyEditorPaths`，`@writes` 已补 `editorSlice.dirtyEditorPaths` 与经 `workspace.setEditorDirtyPaths` 同步后端，并补对应 `@see shared/ipc.ts → workspace.setEditorDirtyPaths`，与第 97-105 行实现一致。
- F4（low，`browserTabsSlice.ts` 音频状态注释绝对化）— 已关闭。第 299 行注释已收窄为「本音频状态更新不写盘；其它整份 tabs 持久化路径仍可能携带运行时字段，重启时由恢复期清洗重置」，与实现一致：`browserUpdateTabAudioState` 路径无 `persist` 调用，同文件 `browserUpdateTab`（271）/`browserSetLocation`（280）/`browserToggleTabMute`（308）/`browserTogglePin`（326）/`browserReorderTabs`（344）等仍整份写盘；`persisted/composite.ts::sanitizeTabs` 在水合时把 `isPlayingAudio` / `isAudioMuted` / `isDownloading` 重置为 `false`，措辞为可证明事实且无绝对化断言。

## 新增发现

- 无。本轮 4 处修复均为定向改动（注释收窄、JSDoc 补全、2 个测试补强），逐条复核未发现回归、契约错误或新的死代码/失效注释；新增测试用例的 stub（`setEditorDirtyPaths`）和导入路径（`../../storageHelpers`）均能正确解析，未引入跨用例状态泄漏（`flushCrossSliceWrites` + `localStorage.clear` 已隔离）。

## 结论

- 需修复项：0
- critical/high/medium/low：0 / 0 / 0 / 0
