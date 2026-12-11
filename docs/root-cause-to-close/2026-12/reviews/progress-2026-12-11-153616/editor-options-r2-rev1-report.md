## 范围

- scope：editor-options
- phase：r2
- rev：1
- 审查材料：`manifest-r2-rev1.md` + 仅 editor-options 名下 7 份 r2 rev1 快照：`hooks/__tests__/filesEditorOptionsPersistence.test.ts`、`hooks/index.ts`、`hooks/useEditorOptions.ts`、`panels/PatchReviewSection.tsx`、`stores/persisted/registry.ts`、`stores/slices/uiSlice.ts`、`stores/slices/uiSliceTypes.ts`。未看其它 scope 的 diff；未改源码、未跑测试、未启服务、未用 git diff/log/show。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- 无承接项：R1 rev2 结论为「需修复项：0」，R1 rev1 的 medium（两面板键串用）已在 rev2 逐环核对关闭。本轮为 R2 rev1 独立清理扫描，不复用旧结论，也不把 R1 的「记录不修」项（functional-setter 覆盖、test-title 措辞）重新计入主表。

## 新增发现

- 无。

### 清理扫描记录（非 finding，供复核）

- 死代码 / 残留 import：`useEditorOptions.ts` 的 `useState` 已移除，新引入的 `useCallback`、`useMemo`、`useAppStore` 均有实际引用；`useBuildEditorOptionsResult` 被两个 hook 各调一次，非孤立助手；`UseEditorOptionsResult` 类型、`useChangesEditorOptions` 导出均有消费者（`hooks/index.ts` → `PatchReviewSection.tsx`）。无残留 useState / 无未用 import / 无无调用方导出。
- 冗余守卫 / 防御性代码：set 回调的 `typeof value === 'function'` 分支并非冗余——grep 证实真实调用方 `EditorSurfaceShell.tsx:305-306`、`FilesPanel.tsx:618,625`、`PatchReviewSection.tsx:173-174`、`useFilesPanelShortcuts.ts:78,81` 均以 `(v) => !v` 函数形式调用；store setter 仅接受 boolean，该包装是必要转换，属合理边界适配而非投机防御。`useCallback`/`useMemo` 依赖数组完整，无失效闭包守卫。
- 临时 / 调试日志：7 份 diff 无 `console.*` / `debugger` / TODO / FIXME。`useFileCreation.ts:207` 的 `console.error` 为既有代码、不在本轮 diff，不审。
- 测试清理：`filesEditorOptionsPersistence.test.ts` 的 `beforeEach(stubStorage)`、`setState` 显式复位均为测试隔离，非冗余守卫；`changes-hook-uses-changes-keys` 末条 `filesWordWrap===true` 是 setter 不串键的隔离断言，非重复断言；标题与断言一致，无失效文案。
- 持久化链路：registry 两个新键 `adl:files.lineNumbers`/`adl:files.wordWrap` 与既有 `adl:changes.*` 键不重叠，`read: readFlag`/`scope: 'global'` 镜像 changes 条目；uiSlice 默认值（true/false）与 registry fallback 一致，setter 经 `persistField` 落盘，uiSliceTypes 补齐字段与签名。无重复定义、无 dead field。

## 结论

- 需修复项：0
- critical/high/medium/low：各 0。
