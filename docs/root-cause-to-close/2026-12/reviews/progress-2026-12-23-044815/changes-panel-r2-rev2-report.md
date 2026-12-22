## 范围

- scope：changes-panel
- phase：r2
- rev：2
- 审查文件（14）：`i18n/en-US/changes.ts`、`i18n/zh-CN/changes.ts`、`changesEditorOptions.test.ts`、`ChangesPanel.tsx`、`changesPanelStatePersistence.test.ts`、`useChangesPanelMenuItems.ts`、`useChangesPanelState.tsx`、`useChangesPanelStateUtils.ts`、`DiffEditorSection.tsx`、`PatchReviewSection.tsx`、`DiffEditorSection.readonlyPreview.test.tsx`、`stores/persisted/registry.ts`、`stores/slices/uiSlice.ts`、`stores/slices/uiSliceTypes.ts`
- 只读审查（r2-rev2 快照 diff + 当前源码 + 跨 scope 调用链上下文 + 测试删除性推演），未改源码/配置，未运行测试套件，未启动 dev server（无端口占用）。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1（low，死代码）：已关闭。`DiffEditorSection.tsx` 中只写不读的 `_collapsedUnchangedDiffRanges` 状态、setter、`PreviewDiffCollapsedRange` 类型导入及 `DiffViewer` 的 `onCollapsedUnchangedRangesChange={setCollapsedUnchangedDiffRanges}` 透传均已移除；全仓 `grep` 在 changes-panel 文件内已无 `_collapsedUnchangedDiffRanges` / `PreviewDiffCollapsedRange` 残留，`useState` 仍被 `editorMountVersion` 等状态使用，无新增未用导入。
- 调用链核对：`DiffViewer` 将可选回调原样转发给 `InlineDiffViewer` / `SideBySideDiffViewer`；未传时为 `undefined`，两侧均安全处理——`InlineDiffViewer` 在 updateListener 中 `if (!onCollapsed) return`、挂载前 `if (onCollapsedRef.current)`、卸载用 `onCollapsedRef.current?.([])`；`SideBySideDiffViewer` 在 `emitCollapsedUnchangedRanges` 中 `if (!onChange) return`、卸载用 `onCollapsedRef.current?.([])`。无生产调用方时不会产生任何 state 更新或空转回调。
- props 类型与测试语义：`DiffViewer` / `InlineDiffViewer` / `SideBySideDiffViewer` 的 `onCollapsedUnchangedRangesChange` 可选 props 与 `PreviewDiffCollapsedRange` 类型仍被 `viewerSync.behavior.test.tsx:256,320,382,394` 消费（用于观察折叠区间数量），删除会破坏这些行为断言，因此保留是必要的；changes-panel 内无测试引用该回调，`DiffEditorSection.readonlyPreview.test.tsx` 已补传必需的 `collapseUnchanged={true}`，其余源码字符串守卫断言不依赖被删状态。本轮移除未改变折叠开关的传递链（`ChangesPanel` / `PatchReviewSection` → `DiffEditorSection` / `DiffViewer` → viewer），无新回归、无本 scope 内死代码。

## 新增发现

- 无。

## 记录不修

- `DiffViewer` 的 `onCollapsedUnchangedRangesChange` 回调在 rev2 后生产侧已无调用方，仅由 `viewerSync.behavior.test.tsx` 作为折叠区间观察口使用；该文件属 diff-viewer scope，按归属不在本报告产出 finding，建议由 diff-viewer scope 确认保留为测试观察口（必要时补注释）或同轮清理。
- 上一轮记录的可选项保持不变：`useChangesPanelMenuItems.ts:31,79` 的 `baseMenuItems` 返回字段仅被测试/内部使用；`DiffEditorSection.tsx:162-169` 的失配判断在作用域切换时恒为真；`changesPanelStatePersistence.test.ts:74` 用例名含 “checked-by-default” 但以显式 `true` 传参（默认值由 `:64-72` 锁定）；`useChangesPanelState.tsx:70` 与 `registry.ts:821-824` 注释枚举持久化键；`changesEditorOptions.test.ts` 的源码字符串守卫与既有风格一致（另：该文件用例名聚焦 auto-collapse 开关，末尾仍保留大纲导航展开的 helper 断言，行为仍被覆盖）。均为可选/风格项，不阻塞。
- 未运行任何自动化测试套件；上述删除性推演基于读取用例与源码。
- `docs/**`（含进度文件）不在 R1/R2 审查范围，留 P5 同步。

## 结论

- 需修复项：0
- critical/high/medium/low：0 / 0 / 0 / 0
