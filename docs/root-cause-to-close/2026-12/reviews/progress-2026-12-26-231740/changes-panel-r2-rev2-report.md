## 范围

- scope：changes-panel
- phase：r2
- rev：2
- 归属文件（7）：`FileNavigatorShell.tsx`、`hooks/index.ts`、`hooks/useFileTreeSelectionExpansion.ts`、`hooks/useFileTreeSelectionExpansion.test.tsx`、`persisted/registry.ts`、`stores/slices/appUpdateSlice.ts`、`stores/slices/__tests__/appUpdateSlice.test.ts`。
- 快照：`.review-diffs/manifest-r2-rev2.md`（base=HEAD）；仅审本 scope 的 rev2 快照与工作区源码上下文。
- 实跑测试：`pnpm --dir adlo/frontend run test:one -- src/app/stores/slices/__tests__/appUpdateSlice.test.ts`（单文件，1 passed / 21 tests passed）；未跑其他测试或完整门禁，其余结论来自读源码 + 删除性推演。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1（r2 rev1，low 死代码）：已关闭。`useFileTreeSelectionExpansion.ts:22-25` 在构造 `currentSelection` 前提前返回并把 `previousSelectionRef.current` 置 `null`，原不可达二次守卫已删除；与旧行为逐分支等价（空工作区/空路径记录 `null`；有效选中先记录 `currentSelection`，再按 `navigatorMode === 'tree'` 且选中变化才调用 `expandFileTreePathChain`）。
- F2（r2 rev1，low 失效测试标题）：已关闭。`appUpdateSlice.test.ts:136` 标题改为 `同版本重复检查不会重复生成更新卡片`，正文断言两次 `checkAppUpdate()` 后 `updateNotifications(state)` 长度为 1，去除了已不存在的「同一天」语义。
- F3（r2 rev1，low 测试标题与断言不一致）：已关闭。`appUpdateSlice.test.ts:165-166` 在跳过版本后补 `await state.checkAppUpdate()` 并断言更新卡片长度为 0，随后 `manual: true` 断言补回 1 条；标题承诺的「自动检查不会」与「手动检查补回」两条行为均有断言（删掉 `appUpdateSlice.ts:207-209` 的跳过拦截后第 166 行会变红）。

## 新增发现

- 无。

## 记录不修

- 文档漂移：本 scope 无新增文档漂移；既有 P5 台账条目已由 R1 记入进度文件，本轮无新增 `P5 台账` 项。

## 结论

- 需修复项：0（无 critical/high/medium/low）
- critical/high/medium/low：0/0/0/0
