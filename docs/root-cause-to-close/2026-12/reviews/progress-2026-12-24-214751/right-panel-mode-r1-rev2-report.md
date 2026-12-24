## 范围

- scope：right-panel-mode
- phase：r1
- rev：2
- 审阅文件（本 scope 归属）：`NavigatorModePane.tsx`、`FileNavigatorShell.tsx`、`BrowserNavigator.tsx`、`PluginsPanel.tsx`、`ChangesTreePanel.tsx`、`__tests__/NavigatorModePane.test.tsx`、`outlinePanelWiring.test.ts`。
- 只读上下文：`NavigatorModePane` 的四个消费方布局（`files-navigator.css`、`files-panel-core.css`、`files-panel-list.css`、`search-panel.css`、`tree-shared.css`、`leftbar.css`、`browser-webview.css`、`browser-tree-dnd.css`、`file-tree-core.css`）、`FileNavigatorTree`、`BrowserNav*Mode` / `BrowserTabTree` / `BrowserOpenTabFlatList`、`PluginSearchMode` / `PluginTree` / `PluginList`、`CustomScrollArea`、既有检索相关源码断言测试（`filesSearchMode.test.ts`、`searchLimitUi.test.ts`、`searchSettings.test.ts`）、`tests-ack-r1-rev2.md`。
- 未运行 vitest / 测试套件；仅做静态审查（含源码结构、CSS 伸缩链与删除性推演）。未启动任何 dev server / 浏览器进程。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1（medium，FileNavigatorShell 的 `search` 模式未接入 `NavigatorModePane`）：**已关闭**。`FileNavigatorShell.tsx:840-1048` 已用 `<NavigatorModePane active={navigatorMode === 'search'}>` 包裹原 `.adl-search-panel`，原来的 `{navigatorMode === 'search' ? ... : null}` 条件卸载已移除；`tree`（`:809`）、`search`（`:840`）、`outline`（`:1050`）三模式全部接入，与 `FileNavigatorToolbar` 的 `'tree' | 'search' | 'outline'` 联合类型一一对应，无遗漏模式。布局核验：新容器 inline `display:flex / flexDirection:column / flex:1 1 auto / minWidth:0 / minHeight:0`，`aside.adl-tool-navigator` 为 flex 列容器，内部 `.adl-search-panel`（`flex:1; min-height:0`）、`.adl-multitree`（`flex:1; min-height:0`）、`.adl-outline-tree-shell`（`flex:1; min-height:0`）与 `.adl-empty-hint--fill`（`flex:1`）的伸缩链仍成立，显隐由 `display`/hidden 切换，无布局回归。其他右侧面板（变更/浏览器/插件）均无模式遗漏；`TerminalPanel` 注释明确无 `navigatorMode` 分支。
- F2（low，`outlinePanelWiring.test.ts` 对 Browser/Plugins 仅断言含 `NavigatorModePane`，可被 import 单独满足）：**已关闭**。`outlinePanelWiring.test.ts:110-135` 新增 `paneCount` 统计 `<NavigatorModePane` 出现次数，分别断言 Files=3 / Changes=2 / Browser=4 / Plugins=3，并逐个断言四面板全部模式的 exact `active={...}` 表达式（Files: tree/search/outline；Changes: outline/`!== 'outline'`；Browser: open/tree/list/search；Plugins: search/tree/list），另断言 Files 的 search active 位于 `className="adl-search-panel"` 之前。删除任一模式的包裹或改错 `active` 条件都会变红（`tests-ack-r1-rev2.md` 记录已分别回退 3 个面板源文件得到 red-proof PASS），不再有 import 即可满足或跨行空断言；全文件无新增跨行正则。
- F3（low，`PluginsPanel` 两处注释仍写「随模式即时替换」与保活实现不符）：**已关闭**。`PluginsPanel.tsx:111-115` 文档注释改为「下方区域各模式首次激活后常驻挂载、随模式切换显隐，不丢失选中项」，`:795` 区域注释改为「各模式首次激活后常驻挂载、随模式切换显隐……仅加载期空表由上方 LoadingRow 分支整体替换」，与 `:798-891` 的 `loading && plugins.length === 0` 分支 + 三个常驻 `NavigatorModePane` 实现逐句一致；同批改动中 `PluginsPanel` / `FileNavigatorShell` / `BrowserNavigator` / `ChangesTreePanel` 未发现其他残留的「即时替换 / 条件挂载」类失效注释。

## 新增发现

- 无。

## 记录不修

- `docs/root-cause-to-close/2026-12/progress-2026-12-24-214751.md` 为文档工件，本 scope 不审；其事项 2 对 FileNavigatorShell 仅写 tree/outline 的描述（以及事项 2 测试接缝）留 P5 文档同步统一核对。
- `FileNavigatorShell.tsx` / `ChangesTreePanel.tsx` 本轮移除了无引用者的 `FileNavigatorShellProps` / `ChangesTreePanelProps` 类型导出（全仓 grep 仅剩定义处，零消费方）；属死导出清理，不是回归。
- `NavigatorModePane.tsx:25` 的 `adl-tool-navigator__mode-pane` 类名仍无对应 CSS 规则（布局由 inline style 承担）；纯样式/可选清理项。
- 常驻隐藏的 Browser/Plugins/Changes/Files 子树在父组件因 `navigatorMode` 重渲染时会随父重渲染（未做 memo 隔离）；可选性能优化项，当前无实测卡顿证据。
- 本 scope 为纯 UI 容器切换，无 IPC / 平台分支；Tauri 与浏览器模式共用同一 React 组件，双端行为一致。
- `ChangesTreePanel.tsx:260` 的 `label="Resize changes navigator"` 为 pre-existing 硬编码英文，不属本轮模式切换修复引入，且非死代码/失效注释类；本轮不扩大范围。

## 结论

- 需修复项：0
- critical/high/medium/low：0 / 0 / 0 / 0
