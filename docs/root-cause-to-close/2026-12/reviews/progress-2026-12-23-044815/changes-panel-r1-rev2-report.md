## 范围

- scope：changes-panel
- phase：r1
- rev：2
- 审查文件（14）：`i18n/en-US/changes.ts`、`i18n/zh-CN/changes.ts`、`changesEditorOptions.test.ts`、`ChangesPanel.tsx`、`changesPanelStatePersistence.test.ts`、`useChangesPanelMenuItems.ts`、`useChangesPanelState.tsx`、`useChangesPanelStateUtils.ts`、`DiffEditorSection.tsx`、`PatchReviewSection.tsx`、`DiffEditorSection.readonlyPreview.test.tsx`、`stores/persisted/registry.ts`、`stores/slices/uiSlice.ts`、`stores/slices/uiSliceTypes.ts`
- 只读审查（r1-rev2 快照 diff + 源码 + 删除性推演），未运行测试套件、未启动 dev server（无端口占用）。
- 复审收敛核对：本 scope 相对 rev1 的变化仅 3 个文件（`useChangesPanelState.tsx` 注释、`registry.ts` 注释、`changesEditorOptions.test.ts` 新增 PatchReviewSection 接线断言），其余文件与 rev1 逐字节同快照。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1（low，`adl:changes.autoCollapse` 注释未同步）— **已关闭**。
  - `useChangesPanelState.tsx:70` 现为“diff 显示开关上提 store（`adl:changes.lineNumbers` / `adl:changes.wordWrap` / `adl:changes.autoCollapse`，Task 23）”，与紧随其后的 `:71-76` 三个 store 读/写一致。
  - `registry.ts:821-824` 分组说明现为“diff 行号/换行/自动折叠开关”，与同组 `:860-866` 的 `'adl:changes.autoCollapse'` 条目一致；其余相邻注释（`uiSliceTypes.ts:271-275`、`registry.ts:868-869` 文件面板段）经核对未再遗漏自动折叠键。
- F2（low，`PatchReviewSection` 自动折叠接线缺回归保护）— **已关闭**。
  - `changesEditorOptions.test.ts:75-84` 新增读取 `PatchReviewSection.tsx` 并断言 `useAppStore((s) => s.changesAutoCollapse)`、`collapseUnchanged={collapseUnchanged}` 存在且不存在 `collapseUnchanged={true}`。
  - 删除性推演：将 `PatchReviewSection.tsx:256` 回退为 `collapseUnchanged={true}` 或删掉 `:71` 的 store 读取，`changesEditorOptions.test.ts` 中 `collapses unchanged lines using the persisted autofold prop instead of a hardcoded true` 的 `toContain` / `not.toContain` 断言均会变红，接线被锁住。
  - tests-ack 一致性：`tests-ack-r1-rev2.md` 对应条目已写明删除 `DiffEditorSection.tsx` / `ChangesPanel.tsx` 的 prop 接线会使其变红；rev2 新增的 PatchReviewSection 断言位于同一用例、同一守卫口径，回退该文件同样会红（ack 未逐断言展开，但所述回退路径成立、无空转）。

## 新增发现

- 无。两处修复均只改注释/测试，未改动运行时行为，未引入新回归；新增的 `PatchReviewSection` 断言路径解析正确（`../../../../src/app/regions/right-panel/panels/PatchReviewSection.tsx`），与同文件既有 `DiffEditorSection.tsx` 断言同口径。

## 记录不修

- 两条已修正的注释仍以枚举具体键的方式描述（§5.8 建议可改为指向定义处）；当前内容与实现一致，不改变事实，属可选风格优化，不进入主表。
- 未运行任何自动化测试套件；上述删除性推演基于读取用例与源码。
- `docs/**`（含进度文件）不在 R1/R2 审查范围，留 P5 同步。

## 结论

- 需修复项：0
- critical/high/medium/low：0 / 0 / 0 / 0
