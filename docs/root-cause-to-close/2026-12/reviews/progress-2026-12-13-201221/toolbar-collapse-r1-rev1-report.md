## 范围

- scope：toolbar-collapse
- phase：r1
- rev：1
- 审查文件（10，按 manifest-r1-rev1.md 归属）：uiSliceTypes.ts / uiSlice.ts / persisted/registry.ts / persisted/__tests__/hydrate.test.ts / slices/__tests__/uiSlicePersistence.test.ts / slices/__tests__/uiSliceToolbar.test.ts / regions/RightPanel.tsx(.test.tsx) / regions/right-panel/ToolSwitcher.tsx(.test.tsx)
- 需求真源：progress-2026-12-13-201221.md 事项 1；用户决策：按面板独立、旧布尔键忽略重置、镜像 navigatorCollapsedByTool 范式。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- 无上一轮 finding（R1 rev1，无基线可比）。

## 新增发现

- 无需修复项。逐项核对结果：

1. 按面板独立语义：`defaultToolbarCollapsed()` 返回 files/changes/browser/terminal/plugins/settings 六键全 false（uiSliceTypes.ts:135-144）；`toggleRightPanelToolbar(tool)`（uiSlice.ts:350-357）展开既有 record 后仅翻转传入槽位 `[tool]: !(state.toolbarCollapsedByTool[tool] ?? false)`，不污染其它槽位。删除性推演：回退成旧单一 boolean 后 `uiSliceToolbar.test.ts` 的 `.toolbarCollapsedByTool.files/.changes` 会抛 TypeError 变红；`ToolSwitcher.test.tsx:97-111` 的两条「active tool only / 不碰 files」断言同样变红。
2. 持久化键：`registry.ts:565-571` 的 `adl:ui.toolbarCollapsed` 声明 `field: 'toolbarCollapsedByTool'`、`fallback: defaultToolbarCollapsed()`、`read: readBooleanRecord`，与 UISlice 字段 `Record<ToolId, boolean>` 一致；`readBooleanRecord`（entry.ts:122-134）要求每个值为 boolean，部分记录 `{files:true, changes:false}` 安全通过、缺键访问得 undefined（falsy=展开，安全默认）。旧键 `adl:ui.rightPanelToolbarCollapsed` 全域零残留，符合「忽略旧键、不加重载层」。删除性推演：删掉 registry 条目后 hydrate/persistence 两用例的 `patch.toolbarCollapsedByTool` 变 undefined 而变红。
3. RightPanel 根节点：`useAppStore((s) => s.toolbarCollapsedByTool[activeRightTool])`（RightPanel.tsx:173）按 activeTool 取状态；`activeRightTool` 来自 `useRightPanelViewProps`（已订阅 store，工具切换触发重渲染），selector 随之重算；className 由纯函数 `rightPanelRootClassName(collapsed, toolbarCollapsed, rightPanelMode)` 整体重算返回新字符串（rightPanelLayout.ts:68-79），无命令式类累积，切换面板不会残留上一面板的折叠类。
4. ToolSwitcher a11y：按钮 `aria-label`、图标、Tooltip 均随 `toolbarCollapsedByTool[activeTool]` 切换（ToolSwitcher.tsx:86-90, 179-193），`onClick` 写 `activeTool` 槽位；该折叠按钮**无** `aria-pressed`（测试 ToolSwitcher.test.tsx:84/119 显式钉住），符合「名称随状态变化不得再加 aria-pressed」。
5. 测试与注释：新增 6 条用例标题与断言一致、删除性推演均成立；新增/改动注释（uiSliceToolbar.test.ts:6-7、ToolSwitcher.test.tsx:82-84、registry.ts:563-564、uiSliceTypes.ts:134/266-270/387）逐句与实现相符，无不可证明的绝对断言；i18n `rightPanelToolbarCollapse/Expand` 在 en-US 与 zh-CN 均存在。

## 记录不修（不进主表）

- 【pre-existing / 判断项，交主代理定夺】ToolSwitcher.tsx:200-205 的「扩大/还原右侧面板」按钮同时具备随状态变化的 `aria-label`（rightPanelExpand ↔ rightPanelRestore）与 `aria-pressed={rightPanelExpanded}`，与简报 §4「两者只能取其一」相悖。该按钮由 `rightPanelExpanded`（面板宽度）驱动、非本轮 activeTool 折叠态控件，且本轮 diff 未触及它（本轮新增的是旁边的工具栏折叠按钮，该按钮已正确去掉 aria-pressed）；无证明其属本次改动，故不记为需修复。若主代理判定纳入，则按 medium 处理。
- 【越界观察 / P5 或他 scope】`adlo/frontend/src/styles/rightpanel-toolbar-collapse.test.ts:40` 注释「折叠态对五个面板统一生效」及 :49 用例名「hides the first-row toolbar of every right panel」仍描述旧全局语义；按面板独立后同一时刻仅 active 面板应用折叠类（CSS 规则本身仍成立）。该文件不在本 scope（manifest 未归属 toolbar-collapse）、本轮未改动，仅作提示。
- 【镜像既有范式，安全】`readBooleanRecord` 原样保留部分记录（缺键 = undefined → falsy = 展开），与 `navigatorCollapsedByTool`/`adl:ui.navigatorCollapsed` 同构且符合用户「与 navigatorCollapsedByTool 一致」的决策；写侧始终写完整六键，故不构成行为缺陷。

## 结论

- 需修复项：0
- critical/high/medium/low：各 0
