## 范围

- scope：toolbar-collapse
- phase：r2
- rev：1
- 审查文件（10，按 manifest-r2-rev1.md 归属）：regions/RightPanel.tsx(.test.tsx)、regions/right-panel/ToolSwitcher.tsx(.test.tsx)、stores/slices/uiSlice.ts、uiSliceTypes.ts、stores/persisted/registry.ts、persisted/__tests__/hydrate.test.ts、slices/__tests__/uiSlicePersistence.test.ts、slices/__tests__/uiSliceToolbar.test.ts
- 需求真源：progress-2026-12-13-201221.md 事项 1（按面板独立 + 持久化、旧布尔键忽略重置、镜像 navigatorCollapsedByTool）
- 本轮性质：R2 清理轮（R1 rev1 已零问题）；完整派发一次，重点清死代码 / 冗余守卫 / 诊断日志 / 测试空转 / 失效注释 / 冗余 per-tool API。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- 上一轮（R1 rev1）主表零 finding，且 rev2 快照中本 scope 与 rev1 逐字节相同（`Scope changes` 未变沿用），无逐条关闭项。
- R1「记录不修」三项在本轮复核后维持：① 扩大/还原按钮 pre-existing 的 name+aria-pressed 冲突——本轮无新证据，按派发约束不得翻案；② `styles/rightpanel-toolbar-collapse.test.ts` 陈旧注释——越界、交 P5；③ `readBooleanRecord` 部分记录保真——镜像既有范式，安全。

## 新增发现

- 无需修复项。清理轮逐项核验如下（均不进主表）：

1. **死代码 / 残留旧键**：对 `adlo/frontend/src` 全量 grep `rightPanelToolbarCollapsed|setToolbarCollapsed|toolbarCollapsedByTool|toggleRightPanelToolbar|defaultToolbarCollapsed`，旧布尔键与旧 setter 零命中（旧键只留在 docs，交 P5）；`toolbarCollapsedByTool` 两处读（RightPanel.tsx:173、ToolSwitcher.tsx:86）、一处写（uiSlice.ts:350-357）、一处 registry 映射（registry.ts:565-571），无仅为兼容的包装层或未消费字段。`defaultToolbarCollapsed()` 被 uiSlice 初始化、registry fallback、两个测试共 3 类消费点，非死导出。
2. **冗余 API / 更简写法**：新增 per-tool 状态只有 `toggleRightPanelToolbar(tool)` 一个 API，无只写不读的 setter；`defaultToolbarCollapsed()` 与 `defaultNavigatorCollapsed()` 文本相同，但按用户「与 navigatorCollapsedByTool 一致」的决策保持独立命名函数，职责清晰，合并会违背镜像决策 → 记录不修（见下）。
3. **根因修后多余防御**：uiSlice.ts:354 的 `[tool]: !(state.toolbarCollapsedByTool[tool] ?? false)` 与相邻 `toggleNavigator`（346 行）同构；对 `undefined`/`null` 而言 `!(x ?? false)` 与 `!x` 结果一致，属镜像一致性而非修后多余守卫，不构成行为缺陷，不报。
4. **诊断日志**：本 scope 10 文件 grep `DBG`/`console.log|debug|info|warn` 零命中；无应删/降级的排障日志。
5. **测试包装层与断言有效性**：`uiSliceToolbar.test.ts` 的 `createMockStore()` 实现最小 `set/get` 让 `createUISlice` 的公共 action 可调用，断言读的是公共 state 字段（非私有方法/内部字段空转）。删除性推演：回退为单一 boolean 后 `.toolbarCollapsedByTool.files/.changes`（33-48 行）、ToolSwitcher.test.tsx:100-110 的 per-tool 断言、hydrate.test.ts:59 与 uiSlicePersistence.test.ts:90 的 patch 断言均变红。`ToolSwitcher.test.tsx` 的 `afterEach` 复位与 `defaultToolbarCollapsed()` import 均被实际使用；`badges` 共用 mock 无冗余字段。
6. **注释 / i18n / 文案漂移**：逐句核对新增/改动注释（uiSliceTypes.ts:134、266-270、387；registry.ts:563-564；uiSliceToolbar.test.ts:6-7；ToolSwitcher.test.tsx:82-84；hydrate.test.ts:53；uiSlicePersistence.test.ts:86）与最终实现一致；「全部展开」「只改传入的面板槽位」均可由代码证明，无「必然/总是/所有…都」等不可证明绝对断言；代码范围内无旧流程术语残留，无失效测试标题。

## 记录不修（不进主表）

- 【pre-existing / 按派发约束不翻案】ToolSwitcher.tsx:200-205「扩大/还原右侧面板」按钮的 name 随状态变化 + `aria-pressed` 冲突：本轮无新证据、非本轮引入、非用户两项需求，维持 R1 结论，保持最小变更。
- 【越界 / P5】`styles/rightpanel-toolbar-collapse.test.ts:40/49` 旧全局语义注释与用例名：不在本 scope、本轮未改，交 P5。
- 【可选优化】`RightPanel.test.tsx:30` 的 `expect(rightPanelSource).toContain('activeRightTool')` 为弱断言（该符号在文件多处出现，不能单独证明折叠态按 activeRightTool 取值）；但核心断言 29/31-33 已能锁定回归，弱断言无害，属可选清理，不记需修复。
- 【镜像一致性】`defaultToolbarCollapsed()` 与 `defaultNavigatorCollapsed()` 文本重复：用户决策要求镜像范式，独立命名函数保留语义独立，合并反而是超界重构。

## 结论

- 需修复项：0
- critical/high/medium/low：各 0
