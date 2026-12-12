## 范围

- scope：right-panel
- phase：r1
- rev：3
- 快照：`.review-diffs/manifest-r1-rev3.md`（只读 `*-r1-rev3.diff`，未运行 git）
- 本 scope 文件（8）：`PluginsPanel.tsx` / `PluginsPanel.test.tsx` / `MultiWorkspaceTerminal.tsx` / `MultiWorkspaceTerminal.current.test.tsx` / `stores/persisted/registry.ts` / `stores/persisted/__tests__/pruneWiring.test.ts` / `styles/regions/rightpanel/files-navigator.css` / `styles/regions/rightpanel/files-panel-core.css`
- 本轮实际变更：`PluginsPanel.tsx`（删 `.adl-plugin-search` / `.adl-tool-search`）、`MultiWorkspaceTerminal.current.test.tsx`（合成手柄移出条目）；`registry.ts` / `pruneWiring.test.ts` / 两个 CSS 与 rev2 完全一致（diff 逐字节同）；`PluginsPanel.test.tsx` 未变（rev2/rev3 blob 同为 `342fd3149`）。
- 未运行测试 / dev server；结论基于源码、快照与 rev2 收到的 CDP 证据。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- **rev2 F1 第 1 点（终端手柄断言是空断言）— 已关闭**：`MultiWorkspaceTerminal.current.test.tsx:182-188` 现在把合成手柄 `container.appendChild(handle)` 挂在 RTL `container` 上，即 `.adl-multitree` / `.adl-multitree-entry` 之外；删除 `KEEP_SELECTION_SELECTORS` 里的 `.adl-tool-navigator__resize-handle` 后 `closest()` 不再命中任何保留项 → 走清除分支 → `:188` 断言变红。注释 `:184-185` 也写明了「挂在目录条目之外，否则空断言」，与实现一致。
- **rev2 F1 第 2 点（插件搜索选择器锁不住 + `.adl-plugin-search` 过宽）— 已关闭**：`PluginsPanel.tsx:57-70` 已删除 `.adl-plugin-search` / `.adl-tool-search`；搜索框仍由既有 `.adl-tool-navigator__context`（`PluginSearchMode.tsx:83` 的 `adl-tool-navigator__context--search`）保留，用例 `PluginsPanel.test.tsx:666-669` 现在验证的是真实行为（删掉 `.adl-tool-navigator__context` 会红），不再假称锁定新增选择器。过宽问题同时消失：搜索模式的「搜索提示 / 无结果」空白区（`PluginSearchMode.tsx:122/124`）恢复为点空白清除，符合「只在侧栏空白清除」。
- **rev2 F1 的 ack 声明 — 已更新**：`tests-ack-r1-rev3.md:12` 改为「删除 `.adl-plugin-flat__row` 或 `.adl-tool-navigator__resize-handle` → 红；搜索框由既有 context 保留（验证行为，不锁新增选择器）」，`:28` 改为「手柄挂在条目外」。与当前实现一致；唯一残留的粒度偏差见「记录不修」第 1 条（不影响测试有效性结论）。
- **rev1 F1（保留区不完整）/ rev2 F2（CSS 缺计算样式证据）— 保持关闭**：三处豁免（插件行 / 搜索 / 手柄、终端整条条目 + 手柄）在代码与用例上均已落实；CSS 证据仍覆盖 base/`:active`/`:hover` 与「无蓝色引导线」，本轮 CSS 未变。

## 新增发现

- 无。

## 关于「是否引入新问题」的复核

- **选择器收窄没有留下洞**：搜索模式仍保留 `button`（筛选 chip）、`.adl-filetree__row` / `.adl-plugin-flat__row`（结果行，`FlatEntryList.tsx:181` + `PluginList.tsx` 的 `rowClassName`）、`.adl-tool-navigator__context`（筛选 + 搜索框头部）；只有空提示空白恢复清除，与「侧栏空白清除」一致。
- **终端用例改动无副作用**：合成手柄只在最后一个断言之后挂到 `container`，不影响 `:171-180` 的三条既有断言；RTL 每例 `cleanup`（`:11`）会清掉它，不跨例泄漏。
- **`.adl-multitree-entry` 的宽度判断维持 rev2 结论**：与浏览器面板 `.adl-browser-entry` 行为一致；`.adl-multitree` 是 `flex:1` 列容器（`files-panel-list.css:13-19`，终端变体只有 `gap:1px` + 底部 padding，`file-tree-core.css:137-142`），条目之下 / 之间 / `aside` 内的空白仍可命中清除，不构成「清不掉选中」。
- **确认无新代码路径**：`registry.ts` 的 `pruneByWorkspaceId` 接线与两条 `pruneWiring` 用例未变；两处 CSS 的 `transition: none` 未变。

## 测试有效性（删除性推演）

- `PluginsPanel.test.tsx::keeps the category selection when the main content area is clicked`：handler 移回 `.adl-tool-surface` → 主内容点击清选中 → 红；删 aside handler → 侧栏空白不再清除 → 红。
- `PluginsPanel.test.tsx::keeps the category selection when clicking plugin rows, search, or the navigator resize handle`：删除行豁免的两个类名（`.adl-filetree__row` + `.adl-plugin-flat__row`）→ 行点击清 → 红；单独删 `.adl-plugin-flat__row` 仍绿（同一节点仍有 `.adl-filetree__row`，成对锁定，见记录不修）；删 `.adl-tool-navigator__resize-handle` → 手柄是 aside 直接子节点、无其它保留祖先 → 红；搜索框断言由 `.adl-tool-navigator__context` 支撑（删该既有选择器 → 红），属行为锁定而非新增选择器锁定。
- `MultiWorkspaceTerminal.current.test.tsx::clears the folder selection when clicking outside the navigator`：删 document 监听或 `setTerminalNavigatorActiveWorkspace(null)` → 红。
- `MultiWorkspaceTerminal.current.test.tsx::keeps the selection when clicking a folder header, entry blank area, or the navigator resize handle`：删 `.adl-multitree-entry` → `:179-180` 红；删 `.adl-tool-navigator__resize-handle` → `:187-188` 红（手柄已在条目外）；三条断言与标题的三个行为一一对应。
- `pruneWiring.test.ts:173-188 / :190-199`：改回 `pruneDirPathsByWorkspace` → 文件键被剪 → 红；分别覆盖 `applyTabPrune` 与 `applyTreeLoadedPrune`。
- CSS：无自动化锁（`resize-handle-stacking.test.ts` 只管 z-index / pointer-events）；本轮为属性值改动，按 `.agents/rules/mandatory-testing.md` 可归 L1，契约由 rev2 的 CDP 计算样式证据覆盖。

## 记录不修

- `.adl-plugin-flat__row` 与 `.adl-filetree__row` 是同一行节点的两个类名（`FlatEntryList.tsx:181` + `PluginList.tsx:326-328`），单独删任一类名用例仍绿，只有同时删两个才红；`tests-ack-r1-rev3.md:12` 的「删除 `.adl-plugin-flat__row` → 红」在粒度上略乐观，实际是成对锁定。删掉 `.adl-plugin-flat__row` 可减噪，不影响行为。
- 终端 `KEEP_SELECTION_SELECTORS` 里的 `.adl-multitree-entry__header` / `.adl-multitree-entry__empty-btn` / `.adl-tool-list__item--terminal-tab` 已被 `.adl-multitree-entry` 覆盖，属防御性冗余（保留可读作「交互元素清单」），无行为影响。
- `PANEL_KEEP_SELECTION_SELECTORS` 的 `[role="dialog"]` / `[role="menu"]` / `.adl-sidebar-menu` 在 handler 只挂 `aside` 后不可达（对话框/菜单都是 portal，且 React 树上也不是 aside 后代）。
- `PluginsPanel.tsx:418` 的 `handlePanelClick` 形参仍写 `React.MouseEvent<HTMLDivElement>`，实际挂在 `<aside>`；未用 `currentTarget`。
- `PluginsPanel.tsx:54` 注释里的「搜索区」措辞：搜索头部（`adl-tool-navigator__context--search`）确实被保留，空提示区则按空白清除；语义无误，若想更精确可写成「搜索框 / 筛选头部」。
- 终端 effect 注释（`MultiWorkspaceTerminal.tsx:109-112`）只枚举了 4 类豁免，未提「整条条目」；权威清单在紧邻的 selector 文档块（`:33-38`），不构成承诺多于实现。
- `.adl-leftbar__resize-handle::before`（`styles/regions/leftbar.css:60-74`）仍保留 150ms 淡出，与右面板/导航列手柄「无淡出」不一致；leftbar.css 不在本轮范围。
- `adl:files.previewMode` 改工作区级剪枝后，已删除文件的键不再由树加载清理（决策代价，工作区移除/重命名仍有路径），键体量小。
- 终端选中态不随 `window` blur 清除（浏览器面板会清），属 `terminalNavigatorPersist.test.ts` 锁定的持久化决策。
- F2 证据为暗色主题；本轮未改 `--text-secondary` token（亮色 `#767676` 不变），不阻塞。
- 文档（进度文件决策枚举、knowledge-base 入口）留 P5 统一同步。

## 结论

- 需修复项：0
- critical/high/medium/low：各 0 / 0 / 0 / 0
