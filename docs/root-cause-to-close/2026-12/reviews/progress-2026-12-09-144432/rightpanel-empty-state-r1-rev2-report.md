## 范围

- scope：rightpanel-empty-state
- phase：r1
- rev：2
- 审查文件（只读本轮 `.review-diffs/*-r1-rev2.diff`，未复用 rev1 快照）：
  - `adlo/frontend/src/styles/regions/rightpanel/tree-shared.css`
  - `adlo/frontend/src/styles/regions/rightpanel/search-panel.css`
  - `adlo/frontend/src/styles/preview-loading-empty-state.test.ts`
  - `adlo/frontend/src/app/regions/right-panel/FileNavigatorShell.tsx`
  - `adlo/frontend/src/app/regions/right-panel/panels/ChangesTreePanel.tsx`
  - `adlo/frontend/src/app/regions/right-panel/outlinePanelWiring.test.ts`
- 未运行测试套件、dev server 或浏览器，未占用端口；判断依据为本轮 diff、工作区源码（含 DOM 结构、调用点、CSS 层叠与测试提取器语义）以及进度文件里主代理已记录的 ui-probe 证据。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- **F1（medium，嵌套段树空态仍贴顶）已关闭。**
  - 最终代码：`tree-shared.css:266-273` 新增 `.adl-multitree-scroll > .adl-multitree { min-height: 100%; }`；`.adl-multitree__empty`（`tree-shared.css:278-286`）保持 `flex:1; min-height:0; align-items:center`。嵌套树根 `.adl-multitree` 本身是 flex 列（`files-panel-list.css:13-19`），空态为其唯一子项，`flex:1` 现可分配高度。
  - 结构核对：`FileNavigatorTree.tsx:70-104` / `ChangesTreePanel.tsx:201-206` 经 `CustomScrollArea` 渲染 `div.adl-multitree`（shell）→ `div.adl-multitree-scroll` → `SectionTreeShell` 根 `div.adl-multitree`（`SectionTreeShell.tsx:92-100`），选择器命中真实 DOM 的直接子关系（`CustomScrollArea.tsx:184-188`）。滚动层 `height:100%`（`files-panel-list.css:3-11`）位于 `flex:1` 外壳内，百分比 `min-height` 有确定参照；全局 `box-sizing:border-box`（`base.css:10-14`）使 `100%` 已扣除滚动层 `padding`，不会再造出几像素可滚动量。
  - 证据一致性：进度文件记录的 ui-probe（注入真实类结构）修复前 `empty.height=66 / top=4`、修复后 `height=392 / centerY=200` 且 `overflow=0`，与上述层叠推演一致（非空树内容更高时 `min-height` 不设上限，仍可滚动，注释同此）。
- **F2（low，「总是该区域唯一内容」绝对断言）已关闭。**
  - 最终注释 `tree-shared.css:275-277` 已改为「调用点只与固定高度的工具栏等兄弟共存（浏览器搜索 / 打开标签页），或本身占据滚动层（嵌套树）——它不参与行高竞争，可安全消费剩余高度」，不再声称「唯一内容」。
  - 逐调用点核对：`BrowserNavigator.tsx:420-434` 的空态位于 `.adl-tool-navigator__content`（flex 列，`browser-webview.css:27-36`），与搜索工具条同级；`BrowserOpenTabFlatList.tsx:86-93` 的空态是 `aside.adl-tool-navigator`（flex 列，`files-navigator.css:3-12`）的直接子项，与固定行高的 context 工具条同级；`SectionTreeShell.tsx:95` 的空态是滚动层内嵌套树的唯一子项。三处都不会与可变行高内容争抢剩余高度，表述与实况相符。
- **F3（low，样式锁漏 `display:flex` 与组件接线）已关闭。**
  - `preview-loading-empty-state.test.ts:185-211` 对 `.adl-empty-hint--fill` 与 `.adl-multitree__empty` 同时断言 `display:flex` + `flex:1` + `align-items:center` + `justify-content:center` + `text-align:center`；`213-219` 锁定 `.adl-multitree-scroll > .adl-multitree` 的 `min-height:100%`；`221-227` 锁定 `.adl-search-results-wrap > .adl-empty-hint` 的 `margin-block:auto`。
  - 接线锁：`outlinePanelWiring.test.ts:71-76` 对 `FileNavigatorShell.tsx` / `ChangesTreePanel.tsx` 源码断言 `className="adl-empty-hint adl-empty-hint--fill"`，两处最终代码（`FileNavigatorShell.tsx:1057`、`ChangesTreePanel.tsx:198`）逐字命中。
  - 删除性推演（读用例 + 读实现，未实跑）：删 `.adl-empty-hint--fill` 或 `.adl-multitree__empty` 的 `display:flex` → 新用例红；删嵌套 `min-height` 规则 → 新用例红；删 `margin-block:auto` → 新用例红；删任一处 JSX 的 `--fill` → 接线用例红。`findRuleGroups`（`styles/testing/cssRules.ts:8-44`）要求选择器前为起始/空白/`>+~`，且 `stripComments` 后不会把注释里的选择器当规则，锁语义成立。

## 新增发现

- 无。按 rev2 主表策略（只收上轮未关闭项与本次修复引入的回归 / 契约错误），本轮未发现需修复项。

### 其他调用点核对（确认修复未波及其他面板）

- `.adl-multitree-scroll > .adl-multitree` 的真实命中面：除文件 / 变更面板的 `SectionTreeShell` 根外，其余 `adl-multitree-scroll` 调用点的直系子元素均非 `.adl-multitree`——`SearchResultsTree.tsx:431-464`（`.adl-multitree-entry`）、`BrowserNavSearchMode.tsx:241`（`BrowserTreeEntryFlatList`）、`BrowserTabTree.tsx:141-152`（`.adl-browser-category`）、`BrowserOpenTabFlatList.tsx:106`（`.adl-browser-entry__tree`）、`PluginList.tsx:315-334`（`p` + `.adl-plugin-flat`）、`PluginTree.tsx:447-`（`.adl-multitree-entry`）、`SearchIgnoreTree.tsx:444-452`（`ul.adl-search-ignore__tree`，且滚动类名不同）；`BookmarkTransferDialogs` 用的是 `adl-search-ignore__scroll*`。新规则只作用于目标场景。
- 全局 `.adl-multitree__empty` 现共有 4 个渲染点（`SectionTreeShell.tsx:95`、`BrowserNavigator.tsx:421/425`、`BrowserOpenTabFlatList.tsx:89`、`MultiWorkspaceBrowser.tsx:16`）：前三处父级为 flex 列且高度确定，`flex:1` 生效并居中；`MultiWorkspaceBrowser` 无消费方（见「记录不修」）。无既有用例断言旧的 `align-items:flex-start`；`MultiWorkspaceTerminal.panelFilter.test.tsx:65,79` 只断言该节点不存在，不受影响。
- `.adl-empty-hint--fill` 仅两处大纲空态使用，均为 `aside.adl-tool-navigator` 的直接子项；`--fill` 规则位于基线 `.adl-empty-hint` 之后，同特异性覆盖 `display:block` 为 `flex`，居中生效。
- `.adl-search-results-wrap` 是 `display:flex; flex-direction:column; flex:1`（`search-panel.css:75-83`），在 `.adl-search-panel`（`search-panel.css:56-64`，`flex:1; min-height:0`）内有确定高度，`margin-block:auto` 能吸收剩余空间；新规则 body 不含字号 / 行高 / 颜色 / `text-align`，不会触发 `preview-loading-empty-state.test.ts:229-241` 的「面板规则只覆盖布局」断言。

## 记录不修

- `preview-loading-empty-state.test.ts:236` 注释「search-panel 已无覆盖，允许为 0」：本轮新增的 `.adl-search-results-wrap > .adl-empty-hint` 使该文件已有 1 条 `.adl-empty-hint` 规则，措辞不再精确；其语义（无字号 / 颜色 / 行高 / 居中覆盖）仍成立。rev1 已记录为可选措辞，未单开修复轮。
- `tree-shared.css:276` 的「固定高度的工具栏」：`aside` 内的工具条实为 `min-height`/内容高度（`files-navigator.css:14-27`、`130-137`），并非严格定高；其实质结论（不 `flex` 增长、不与空态争剩余高度）成立。若后续再动这行，建议改为「不参与剩余高度分配的工具栏」。
- `tree-shared.css:276` 复述了调用点清单（浏览器搜索 / 打开标签页）：属可枚举清单，随新增调用点会漂移；后续可改为指向定义处（审查简报 §4.8 倾向不复述清单）。
- `FileNavigatorShell.tsx:1057` / `ChangesTreePanel.tsx:198` 用 `t.noDiagnostics`（「当前没有诊断」/「No diagnostics for the current file」）作「文档大纲」空态文案，语义不贴合；pre-existing，本轮只加类名，需中英双改，另开事项。
- `ChangesTreePanel.tsx:248` `label="Resize changes navigator"` 为硬编码展示文本（未走 i18n）；pre-existing，不在本轮 diff 行内。
- `MultiWorkspaceBrowser.tsx:15-16` 仅被 `workspace-browser/index.ts` 导出、无实际消费方；其 `.adl-multitree__empty` 父级无确定高度，`flex:1` 实际退化为内容高度，运行时无影响，pre-existing 死代码。
- 可选：`.adl-empty-hint--fill`（`tree-shared.css:241-248`）与 `.adl-multitree__empty`（278-286）重复声明 `flex:1 / min-height:0 / display:flex / 居中`，后续可抽公共规则或组合类，非必须。
- 证据说明：F1 的修复验证来自 ui-probe 在 browser mode（5174）注入真实类结构后的 `getBoundingClientRect` / 滚动视口读数，而非真实「无工作区」会话；结构推演与读数一致，建议主代理把该证据与「注入方式」一并留在进度文件（R1 不据此重开 F1）。

## 结论

- 需修复项：0
- critical/high/medium/low：0/0/0/0
