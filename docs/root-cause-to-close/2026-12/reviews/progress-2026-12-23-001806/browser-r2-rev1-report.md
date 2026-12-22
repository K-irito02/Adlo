## 范围

- scope：browser
- phase：r2
- rev：1
- 审查文件（owner scope）：
  - `adlo/frontend/src/app/stores/actions/browserCleanupActions.ts`
  - `adlo/frontend/src/app/stores/actions/__tests__/browserCleanupRemove.test.ts`
  - `adlo/frontend/src/app/stores/slices/browserTabsSlice.ts`
  - `adlo/frontend/src/app/stores/slices/__tests__/browserTabsSlice.test.ts`
- 只读上下文：`utils/workspacePaths.ts`、`stores/editorDirtyPathsSync.ts`、`stores/actions/workspaceActions.ts`、`stores/persisted/composite.ts`、`stores/slices/browserSlice.ts`、`stores/slices/browserPanelPersistence.test.ts`、`features/browser/BrowserIframeStack.tsx`、`.review-diffs/browser-r1-rev2-report.md`
- 本轮只做 R2 清理审查；未运行测试套件，测试有效性按删除性推演核对。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- 无上一轮 R2 finding（R1 rev2 结论为零，本轮为 R2 首个快照）。

## 新增发现

### 清理项核对（均无问题）

- 死代码 / 无消费方导出：`browserCleanupActions.ts` 新增导入 `filterDirtyEditorPathsForWorkspace` 与 `syncEditorDirtyPathsToServer` 均被第 99、103 行直接消费；`browserUpdateTabAudioState` 仍有生产调用方 `BrowserIframeStack.tsx:37`，删去写盘后参数 `isMuted` 仍用于更新 `next.isAudioMuted`（第 294-296 行），无残留未使用变量。
- 冗余守卫：`if (nextDirty.length === currentDirty.length) return state` 与同仓 `workspaceActions.ts:342-348` 的脏路径早退写法一致，`filterDirtyEditorPathsForWorkspace` 只会删除条目、长度不变即无变化，判定成立。
- 诊断日志：本轮无新增/保留诊断日志。
- React 接线可达性 / 清理链：删除 `browserUpdateTabAudioState` 的 `persist('adl:browser.tabs', ...)` 后，同文件其余整份写盘路径（`browserUpdateTab` / `browserSetLocation` / `browserToggleTabMute` / `browserTogglePin` / `browserReorderTabs` / `browserCloseAllTabs` 等）与 `composite.ts::sanitizeTabs` 恢复期重置链均在位；注释第 299 行「不写盘 / 其它整份 tabs 持久化路径仍可能携带运行时字段，重启时由恢复期清洗重置」与实现一致，无失效术语或绝对化断言。
- 测试有效性（删除性推演）：
  - `browserTabsSlice.test.ts:39-56`：恢复 `isMuted !== undefined` 时的 `persist` 后，`flushCrossSliceWrites()` 落盘，`localStorage.getItem('adl:browser.tabs')` 非 null，第 55 行变红；用例标题「updates state without persisting runtime audio flags」与断言一致。
  - `browserCleanupRemove.test.ts:76-93`：删去 `browserCleanupActions.ts:97-105` 的 `set` 分支后 `dirtyEditorPaths` 仍含 `ws-2:a.txt`，第 89 行变红；仅删 `syncEditorDirtyPathsToServer` 则第 92 行变红；标题「清除其脏编辑标记并只同步当前工作区路径」与两条断言一致。
- 重复逻辑 / 可简化项：`removeWorkspaceFromSidebar` 的脏路径过滤是单工作区整段清理，与 `workspaceActions.ts` 的单路径树删除不是同一逻辑，无需合并；测试 stub 的 `setEditorDirtyPaths` 被新用例消费，非死配置。

## 记录不修

- `browserCleanupActions.ts:98` 的 `state.dirtyEditorPaths ?? []`：`StoreState` 约定该字段恒为数组（`editorSlice.ts:181`），生产上 `?? []` 是多余兜底，仅因 `browserCleanupRemove.test.ts` 的 `makeStore` 未初始化该字段而被测试间接依赖。属可选防御清理（不改变行为），保留记录，不列需修复。
- `browserTabsSlice.ts:303-310` `browserToggleTabMute` 仍 `persist('adl:browser.tabs', nextTabs)`，而 `composite.ts::sanitizeTabs` 恢复时会把 `isAudioMuted` 重置为 false，落盘的静音字段会被丢弃；这是 diff 外既有设计，且第 299 行注释已明确整份持久化路径由恢复期清洗兜底，删除属可选优化，保留记录，不列需修复。

## 结论

- 需修复项：0
- critical/high/medium/low：0 / 0 / 0 / 0
