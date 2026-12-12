## 范围

- scope：terminal-actions
- phase：r1
- rev：2
- 审查文件（11）：`TerminalPaneActions.tsx`、`TerminalPaneView.tsx`、`__tests__/TerminalPaneActions.test.tsx`、`TerminalPanel.tsx`、`__tests__/TerminalPanel.test.tsx`、`CenterTerminalView.tsx`、`__tests__/CenterTerminalView.test.tsx`、`i18n/zh-CN/terminal.ts`、`i18n/en-US/terminal.ts`、`styles/regions/rightpanel/terminal-panel.css`、`styles/terminal-pane-actions-visibility.test.ts`
- 本轮实际变化仅 2 个测试文件（`TerminalPaneActions.test.tsx`、`terminal-pane-actions-visibility.test.ts`），其余 9 个文件的 rev2 快照与 rev1 一致（逐文件比对 diff 体积与内容），只读核对上下文，不重复产出 finding。
- 只读核对（上下文）：`styles/testing/cssRules.ts`（`findRuleGroups` / `ruleBody` 的取块口径）、`i18n/__tests__/keys.test.ts`（双语键并行测试）。
- 未启动 dev server / 浏览器，未占用端口；未运行任何测试或 git 命令；除本报告外未写任何文件。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- **F1（low，死代码：恒真空断言 + 标题承诺大于断言）→ 已关闭。**
  - 恒真断言已删除：`TerminalPaneActions.test.tsx:67-70` 现在只断言 `.adl-terminal-region-actions` 容器存在；`is-always-visible` 在 `adlo/**` 的 `*.{ts,tsx,css}` 中已零命中（rev1 时仅此一处）。
  - 标题已降级为指向守卫：「默认由 CSS 隐藏（容器存在；显露规则由 CSS 守卫锁）」，不再宣称本用例验证显隐行为。
  - 「默认隐藏」行为获得真实断言：`terminal-pane-actions-visibility.test.ts:20-23` 用 `ruleBody(terminalCss, '.adl-terminal-region-actions')` 断言基规则含 `opacity: 0`。
  - 删除性推演（读实现 + 读提取器口径，未实跑）：`cssRules.ts:51-59` 的 `ruleBody` 取 `findRuleGroups(css, selector)[0]` 的输出；该选择器在整份 `terminal-panel.css` 首次出现即基规则（`terminal-panel.css:542`，之前无同名子串；行 532-540 的前置注释不含花括号，`groupStart` 后第一个 `{` 就是基规则），因此 `base` 恰为行 543-554 的声明体，含行 550 的 `opacity: 0;`。删掉行 550 → 断言变红；若整条基规则被删，首个命中会落到 `:561` 的显露规则（体为 `opacity: 1`）→ 同样变红，无误绿路径。

## 新增发现

- 无。

## 记录不修

以下为 rev1 已记录、本轮核实仍成立的事项（不进主表，保留给后续轮次/主代理收尾）：

- **文档待 P5 同步**（P4 边界外）：动作区收窄为「最大化/还原 · 关闭」、显露条件由 `:focus-within` 改为 `:has(:focus-visible)`；`docs/knowledge-base/interaction/terminal/**`、`docs/operations/ui-manual/**`（`check:repo` 校验 ui-manual 引用的选择器仍存在）、进度文件若仍描述清空按钮或旧显露条件，由 P5 统一同步。
- **i18n 退役键无显式「不得复活」锁**（可选）：`terminalPaneClearLabel` 已双语同时删除（`keys.test.ts:640-653` 的顶层键并行测试保证一致），复活保护由 `TerminalPaneActions.test.tsx:41` 与 `CenterTerminalView.test.tsx:448` 的「无『清空内容』按钮」断言承担；是否补字典级 `not.toHaveProperty` 锁由主代理按仓库惯例取舍。
- **`:has(:focus-visible)` 的失效回归不可在 jsdom 复现**：新用例只能做 CSS 文本断言；该选择器在本仓已有落地先例（`styles/regions/titlebar.css:624`、`styles/components/tab-clip.css:33`），支持性风险低。按简报 §5.7，请主代理在收尾附 `ui-probe.mjs` 的 `getComputedStyle` 读数（默认 `opacity: 0`；`:hover` 命中 `opacity: 1`；点击按钮后鼠标移开恢复 `0`）。本报告不以此计 finding。
- **鼠标点击后的残留焦点**（用户 2026-12-12 明确要求的行为取舍，rev2 未变）：点击后焦点留在按钮上但不匹配 `:focus-visible`，指针移开即隐藏，形成「已聚焦但不可见」的按钮；键盘用户不受影响（Tab 进入会命中 `:has(:focus-visible)` 立即显露）。风险低，不要求改代码。
- **styles 测试的注释敏感负向断言**（可选优化）：`terminal-pane-actions-visibility.test.ts:31` 仍直接对整份 CSS 原文断言 `not.toContain('.adl-terminal-region-actions:focus-within')`，将来在注释里写旧选择器会误红；改用 `listRuleGroups` / `exactRuleBody` 按选择器比对即可。
- **rev1 的删除完整性结论不变**：`XtermTerminalHandle`（`clear` / `getSelection`）零引用、`terminal.clear()` / `scrollToBottom()` 无调用点、`IconClearDisplay` 仍被 `features/bookmarks/BookmarkTransferDialogs.tsx` 使用、`terminalPaneClearLabel` 全仓零命中——无死代码/死文案残留。

## 结论

- 需修复项：0
- critical/high/medium/low：各 0 / 0 / 0 / 0
