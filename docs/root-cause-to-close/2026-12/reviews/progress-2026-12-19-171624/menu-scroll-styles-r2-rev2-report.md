## 范围

- scope：menu-scroll-styles
- phase：r2
- rev：2
- 本轮改动文件（7，按 manifest Scope ownership 归属本 scope）：`adlo/frontend/src/styles/components/menu-scroll-area.css`、`adlo/frontend/src/styles/components/reveal-scrollbar.css`、`adlo/frontend/src/styles/components/settings.css`、`adlo/frontend/src/styles/menu-scroll-area.test.ts`、`adlo/frontend/src/styles/regions/rightpanel/file-tree-browser.css`、`adlo/frontend/src/styles/testing/cssRules.ts`、`adlo/frontend/src/styles/workspace-settings.test.ts`
- 本轮复核最新快照 rev2 全量 diff：相对上一轮实质变化为 `settings.css`（F1 注释 + 下拉列表注释/滚动声明）与 `workspace-settings.test.ts`（删除空转用例）；其余 5 文件与 rev1 一致并重新核对无回归。
- 本轮未运行任何测试套件；结论来自逐字阅读 diff / 实现与删除性推演。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1（settings.css:26,104 水平 RevealScrollbar 注释失实）— **已关闭**：`settings.css:26` 已改为「内容区真正横向溢出 → 水平 HScrollbar 出现」；`settings.css:104` 已改为「内容区外层：垂直 RevealScrollbar 与水平 HScrollbar 的定位宿主」。与实现 `SettingsPanel.tsx:1354-1356`（单个垂直 `RevealScrollbar controller={contentScrollbar}` + `HScrollbar controller={hostScrollbar}`）一致；`settings.css:889` 下拉注释同步改为「列表仅纵向滚动，滚动条复用项目垂直 RevealScrollbar」，与 `SettingsSelect.tsx:58` 及实现吻合；全 scope 已无残留「水平 RevealScrollbar」表述（`terminal-panel.css:100` 为既有正确表述「垂直 RevealScrollbar + 水平 HScrollbar」，不在本 scope diff 内）。
- F2（workspace-settings.test.ts:436-440 空转 `[data-axis='horizontal']` 守卫）— **已关闭**：该 `it(...)` 用例连同失实注释已整体删除；全仓 `adlo/frontend/src` 已无 `data-axis` 引用。真实横向 Reveal 负向守卫（`menu-scroll-area.test.ts` `ships no horizontal reveal scrollbar styles`）与历史写法正向自检（`self-check: the historical horizontal reveal rule is detected`，经共享 `listRulesUsingClass`）均保留，删除性推演成立：重新加入 `.adl-reveal-scrollbar--horizontal` 规则或破坏 `selectorReferencesClass` 均会变红。`workspace-settings.test.ts` 其余断言仍在使用 `revealCss`，无未用变量或孤立标题。

## 新增发现

- 无。复核本次修复附带改动：`settings.css:965-970` 将 `.adl-settings-dropdown__list` 的 `overflow: auto` 改为 `overflow-y: auto; overflow-x: hidden`，与需求真源（菜单卡片横轴裁剪、仅纵向滚动）、`menu-scroll-area.test.ts` 的 `exactRuleBody` 断言（要求 `overflow-y: auto` + `overflow-x: hidden`）及 `.adl-settings-dropdown__item > span` 的 `overflow: hidden; text-overflow: ellipsis` 裁剪口径一致，未引入新回归；`settings.css` 该规则块无残留过渡/动画声明需清理。其余 5 个 scope 文件（`menu-scroll-area.css`、`reveal-scrollbar.css`、`file-tree-browser.css`、`cssRules.ts`、`menu-scroll-area.test.ts`）复核无注释漂移、无测试标题与断言不符、无死代码/无生产者规则，`tests-ack-r2-rev2.md` 10 条删除性推演与断言一致。

## 记录不修

- 本轮未运行测试套件；如需复验，仅按契约运行受影响单文件，最终由主代理执行门禁。
- 文档/治理文件（进度文件、`.agents/rules/ui-patterns.md` 旧「双 RevealScrollbar」规范）同步留 P5，不列入需修复项。

## 结论

- 需修复项：0
- critical/high/medium/low：0/0/0/0

<!-- 返回前运行：pnpm --dir adlo run review:report -- check <本文件>（退出码 0 才算完成） -->
