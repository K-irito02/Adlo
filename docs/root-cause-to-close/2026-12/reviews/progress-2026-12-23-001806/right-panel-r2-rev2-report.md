## 范围

- scope：right-panel
- phase：r2
- rev：2
- 审查 `manifest-r2-rev2.md` 中 `### right-panel` 归属的 37 个文件；本轮为 R2 rev2 定向复审，重点逐条核实 R2 rev1 的 3 条 low 修复是否关闭、是否引入回归/契约错误，并回扫相关调用点、测试与注释。未启动 dev server / 浏览器（未占用端口）；未运行完整测试套件或单测，结论基于源码、调用点检索与删除性推演。本轮无 CSS 改动，无生产者 CSS 检查不适用。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1（low，`useDebouncedFileEdit` 未消费的 `clearTimers` 返回 / `previewEditGuardWiring.test.ts` 的 `parse` 返回 `source`）：**已关闭**。`useDebouncedFileEdit.ts:32-37` 的 `clearTimers` 保留为内部 callback，仅由 `:39` 的 `useEffect` cleanup 使用；`:89` 已改为 `return { handleEditorChange };`。全仓检索 `clearTimers` 在 right-panel 相关文件仅剩 hook 内部定义与 cleanup（其它命中为 `useTooltip.ts` / `useFoldMarkerAutoHide.ts` 各自局部变量）。`previewEditGuardWiring.test.ts:6-17` 的 `parse` 已返回 `{ sf }`，文件内各调用点仅解构/读取 `.sf`，无 `.source` 引用；AST 断言逻辑未被削弱。
- F2（low，`shouldIgnoreStalePreviewEcho` 不可达 `previewEnabled` 分支）：**已关闭**。`editorDocSync.ts:11-16` 参数已收窄为 `{ pendingDraft, previewContent }`，判定仅剩 `pendingDraft !== undefined && pendingDraft !== previewContent`；`DiffEditorSection.tsx:160-163` 保留 `if (previewEnabled) { setEditedContent(changePreviewContent); return; }` 早退，`:168-171` 调用不再传 `previewEnabled`。全仓检索 `shouldIgnoreStalePreviewEcho` 仅剩该唯一生产调用点与 `editorDocSync.test.ts`；行为与修复前等价（previewEnabled=true 仍直接同步基线，编辑模式仍由 pending 草稿是否滞后决定是否跳过回声）。`editorDocSync.test.ts:11-30` 已同步移除 `previewEnabled` 入参，三个断言（草稿更新→true、草稿与预览一致→false、无草稿→false）仍能锁住 helper 判定，注释与最终行为相符。
- F3（low，`SideBySideDiffViewer` 只写不读 refs）：**已关闭**。`SideBySideDiffViewer.tsx` 中已无 `mergeViewARef` / `mergeViewBRef` 的声明、赋值与置空语句；全仓 `adlo/frontend/src` 检索这两个标识符为零命中，`mergeViewRef`、`editorViewA/B`、`mergeViewRef.current?.a/b.requestMeasure()` 等读取路径保持不变，清理无残留引用或失效导入。

## 新增发现

- 无。三处修复均为收窄返回值/参数或删除只写状态，未改变生产行为与组件契约；相关注释与测试标题仍与实现一致，未发现新增死代码、冗余守卫或跨文件引用断裂。

## 记录不修

- 沿用 R2 rev1 的「记录不修」项（`useReadOnlyEditGuard.ts` 组合事件 handler 可复用 `blockEditEvent`、`ChangesPanel.tsx` 的 `guardCategory`/`changeDeleted` 可选抽 helper、`fileTypeRouter.ts::isEditableFileCategory` 与 `heavyLimits.ts` 判定同形、`DiffEditorSection.tsx` 两个 effect 保留分拆），均为可选简化或有意保留的时序，本轮无回归。
- 未运行测试：本次仅做源码与调用点核对；删除性推演上三处修复均不涉及新增测试锁（F1/F3 为删死代码，F2 同步更新既有 helper 单测与调用），既有 `editorDocSync.test.ts`、`useDebouncedFileEdit.test.ts`、`previewEditGuardWiring.test.ts` 仍有效；最终门禁由主代理执行。

## 结论

- 需修复项：0
- critical/high/medium/low：0 / 0 / 0 / 0
