## 范围

- scope：plugin-panel
- phase：r2
- rev：8
- 快照：`.review-diffs/manifest-rev8.md` + `*-rev8.diff`（只读全量快照，只审本 rev；`uiSlice.ts` 在 rev8 无 diff 文件，等价于与 base `5a7070a18` 净变化为零，已另行读工作区源码确认）
- 审阅文件：`adlo/frontend/src/styles/regions/rightpanel/terminal-panel.css`、`adlo/frontend/src/styles/status-filter-consistency.test.ts`、`adlo/frontend/src/app/stores/slices/uiSlice.ts`
- 只读上下文：`styles/testing/cssRules.ts`（`findRuleGroups`/`exactRuleBody`/`listRuleGroups` 的真实实现）、`files-navigator.css`、`files-panel-core.css`、`browser-webview.css`、`search-panel.css`、`terminal-panel.css` 全文、`rightpanel.css` 的 @import 顺序、`PluginSearchMode.tsx`/`BrowserNavigator.tsx`/`TerminalPanel.tsx` 的挂载类名、全仓 `@stores/slices/uiSlice` 与 `slices/uiSlice` 导入图、`uiSliceTypes.ts`/`uiSliceWidths.ts`/`persisted/registry.ts`/`uiSliceWidths.test.ts` 常量消费点、`SearchInput.tsx`

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- **F1(medium, 副作用) → 已关闭**。`terminal-panel.css:532-535` 现为一段说明注释，原 `.adl-tool-navigator__context--search { padding-top: 0 }` 规则已删除（rev8 diff 只删 3 行、加 4 行注释）。全仓重新检索该选择器：除 `files-navigator.css:130`（唯一共享定义）外，仅 `files-panel-core.css:736/760`、`browser-webview.css:39/49`、`status-filter-consistency.test.ts:148`、`plugin-panel-shell.test.ts:102`、以及两个挂载点 `PluginSearchMode.tsx:63` / `BrowserNavigator.tsx:355` 命中，**没有任何新规则再声明该容器的 padding**。层叠推演（静态可证）：该元素同时挂 `adl-tool-navigator__context`（`files-navigator.css:14`，`padding: var(--space-1) …`）与 `--search`（`:130`，`padding: var(--space-2)`），两者同为 0-1-0 且 `--search` 在后 → 计算 `padding` 四边统一为 `--space-2`（tokens.css:19 = 8px），与下沉前面板侧 0-2-0 规则同值。`--space-2` 已核实为 8px。无需浏览器即可闭合（无残留竞态规则）。
- **F3(low, 死代码) → 已关闭**。`uiSlice.ts:41-43` 的 `BROWSER_NAVIGATOR_WIDTH_MIN` / `_MAX` / `DEFAULT_BROWSER_NAVIGATOR_WIDTH` 三行再导出已不存在（当前 `export { … }` 段 28-47 行只含 LEFT/RIGHT/FILES/CHANGES/GITHUB/SETTINGS 组）。全仓从 `slices/uiSlice` 导入的仅 4 处：`SettingsPanel.tsx:78-81`（SETTINGS_*）、`useRightPanelLayout.ts:2`（RIGHT_PANEL_*）、`StoreState.ts:8`（type UISlice）、`slices.ts:20`（类型/createUISlice）；`grep BROWSER_NAVIGATOR_WIDTH|DEFAULT_BROWSER_NAVIGATOR_WIDTH` 的消费方全部走 `uiSliceTypes` / `uiSliceWidths` / `persisted/registry` / `uiSliceWidths.test.ts`，无一处经 barrel。至此 plugins 与 browser 两侧同为「不加 barrel 出口」，与 rev7 报告要求的「二选一、别只改一半」一致。

## 新增发现

- 无（本轮三条文件均未引入新 finding）。

### 定向复核 1：F1 的契约修复是否真能抓住该回归（删除性推演，已实算）

按 `status-filter-consistency.test.ts:130-180` 的真实逻辑（`allRightPanelSheets` 全量扫描 32 份 rightpanel 样式表、`rule.selector.endsWith(selector)`、剥注释后 `OWNED_PROPERTIES` 匹配）用同一份 `cssRules.ts` 实现复算：

- 当前树（baseline）→ 失败项 `[]`。
- 把 `.adl-tool-navigator__context--search { padding-top: 0; }` 注入 `terminal-panel.css`（即 F1 原样回归）→ 失败项恰好 1 条：
  `terminal-panel.css must not redeclare .adl-tool-navigator__context--search appearance`。
  对应断言是 `:175-177` 的 `expect(redeclared, …).toBe(false)`。**该断言会变红，契约抓得住**（`padding-top` 确在 `OWNED_PROPERTIES` 内，`(?:^|[;{])\s*padding-top\s*:` 命中 `padding-top: 0`）。
- 追加三条同类注入复核覆盖面：注入到 `browser-webview.css` 的 `padding-top: 0` 同样被抓住；注入 `margin-top: 0`（非外观白名单属性）不报——符合「只锁外观本体」的设计意图。
- 结论：F1 的守卫不是空转。注意它只能抓「同名选择器 + 外观属性」，抓不到子规则变体（见记录不修第 2 条），但 F1 的具体回归形态（裸选择器 `padding-top`）在覆盖范围内。

### 定向复核 2：契约扩大是否误伤合法分层（32 份全量扫描）

对 `.adl-tool-navigator__context--search` / `.adl-tool-search--navigator` / `.adl-tool-navigator__summary-label` 三个选择器全量扫描 `adlo/frontend/src/styles/regions/rightpanel/*.css`，非 `files-navigator.css` 侧只有两处命中，均判为合法（断言不触发）：

- `search-panel.css:13` `.adl-tool-search--navigator { width: 100%; min-width: 0; }` — 只设布局尺寸，无语义外观属性 → `OWNED_PROPERTIES` 不命中，放行；与测试注释 `:142-144`「search-panel.css 只设 width/min-width 属合法分层」逐字相符。
- `files-panel-core.css:754` `.adl-plugin-search .adl-tool-navigator__summary-stat.is-active .adl-tool-navigator__summary-label {` — 后缀为 `.is-active ` 命中 `/:\.is-active\s+$/` 豁免 → 放行；body 只有 `color` / `font-weight`（非外观白名单）→ 双重放行。
- 勘误性核对：`files-panel-core.css:890` 的 `.adl-plugin-detail__summary-label` **不**误命中（`endsWith('.adl-tool-navigator__summary-label')` 为假，前缀不同）；`changes-panel.css` 无同名选择器；`browser-toolbar.css`/`search-panel.css` 的 `.adl-tool-search--address` / `.adl-tool-search` 与受检选择器不重叠。
- 结论：白名单收窄到「外观属性」后，10+ 份样式表的合法用法（基础类、布局修饰、激活态排版、其它面板的 summary-label 排版）**均未被误判**。

### 定向复核 3：测试本身不空转

- `:152-155` 每个选择器先断言共享规则确实存在（`exactRuleBody(...).not.toBeNull()`）——删掉 `files-navigator.css` 的共享定义会先红。
- `:156-159` 跳过 `files-navigator.css` 自身，避免把真源自判为「重复声明」。
- `allRightPanelSheets` 由 `readdirSync` 动态枚举，本轮用例覆盖面随目录增长自动扩大，不会像 rev7 那样漏掉 `terminal-panel.css`。
- 用例标题「defines the navigator search area and search box only in the shared stylesheet」仍有至少一个会失败的断言（体验证 1 的注入结果），不属 §5.9 失效文案。

## 记录不修

- `terminal-panel.css:535` 与 `status-filter-consistency.test.ts:136-137` 的「R2 复审实测 8px → 0」措辞：其中「8px → 0」由特异性/import 顺序推演可证（`--space-2`=8px，两条 0-1-0 同场后者胜），但「实测」是否走了 `ui-probe.mjs` 无法从代码/快照自证。纯措辞，且删掉孤儿规则后计算值必然为 8px（无竞态规则），不影响结论；若主代理未真正采集计算样式，建议 P5 把「实测」降级为「按层叠推演」。不作为需修复项。
- `status-filter-consistency.test.ts:130-180` 的 `endsWith(selector)` 对不同名子规则不生效：`.adl-tool-search--navigator:focus-within { outline: … }`、`.adl-tool-search--navigator input { background: … }` 这类「共享规则已定义的子规则副本」注入后**不被抓**（已用注入复算确认）。这是 rev7 就存在的 `endsWith` 判定口径，rev8 的白名单收窄并未使之变差，也无现存违规；若将来要防「子规则层级复刻」，可改为「选择器以该选择器开头且不是该选择器本身」并保留白名单。属可选加固，不计入本轮。
- `status-filter-consistency.test.ts:139`「`summary-label` 只对比『裸选择器』」措辞偏宽：实现其实是「后缀匹配 + `.is-active` 豁免 + 外观白名单」，例如 `.adl-plugin-search .adl-tool-navigator__summary-label { padding-top: … }` 仍会被判为重复声明。措辞比实现更严，无假绿风险，纯注释精度问题，留 P5/后续。
- 修复证据（brief §5.7）本次以「删规则 + 静态层叠推演」闭合：该选择器现存声明只剩 `files-navigator.css:130` 一条，无同特异性竞争者，计算 padding 唯一确定为 `--space-2`；如需浏览器 `getComputedStyle` 证据，由主代理在收尾轮按 `desktop-ui-verification.md` 补充，不在本报告重开 finding。

## 结论

- 需修复项：0
- critical/high/medium/low：各 0
