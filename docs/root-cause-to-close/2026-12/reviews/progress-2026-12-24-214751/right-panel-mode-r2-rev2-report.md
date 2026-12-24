## 范围

- scope：right-panel-mode
- phase：r2
- rev：2
- 审阅文件（本 scope 归属）：`adlo/frontend/src/app/features/browser/BrowserNavigator.tsx`、`adlo/frontend/src/app/features/plugins/PluginsPanel.tsx`、`adlo/frontend/src/app/regions/right-panel/FileNavigatorShell.tsx`、`adlo/frontend/src/app/regions/right-panel/NavigatorModePane.tsx`、`adlo/frontend/src/app/regions/right-panel/__tests__/NavigatorModePane.test.tsx`、`adlo/frontend/src/app/regions/right-panel/outlinePanelWiring.test.ts`、`adlo/frontend/src/app/regions/right-panel/panels/ChangesTreePanel.tsx`。
- rev1 → rev2 实际增量：仅 `outlinePanelWiring.test.ts` 变化（其余 6 个 scope 文件 diff 字节一致）；本轮以此修复项及完整 rev2 diff 上下文复核。
- 只读上下文：`styles/regions/rightpanel/*.css`（`files-navigator.css`、`files-panel-core.css`、`browser-webview.css`）、`stores/types.ts`、`stores/slices/uiSlice*.ts`、`ChangesNavigatorToolbar.tsx` 等。未运行测试套件 / dev server；仅静态核对与删除性推演。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1（`outlinePanelWiring.test.ts:14-17` 零引用 `_fileNavigatorTreeSource` 死读取）：**已关闭**。当前文件已删除该 `readFileSync(new URL('./FileNavigatorTree.tsx', ...))` 读取；文件内剩余 12 个 `readFileSync` 变量（含本 rev1 新增的 `browserNavigatorSource` / `pluginsPanelSource`）均在用例断言中被引用，无新的零引用读取，无未使用 import。其余断言（含「keeps every navigator mode pane mounted across mode switches」四面板 3/2/4/3 个 `<NavigatorModePane` 与各 active 条件）保持原样，删除死变量不影响任何用例通过/失败面。

## 新增发现

- 无。

## 记录不修

- `NavigatorModePane.tsx:25` 的 `className="adl-tool-navigator__mode-pane"` 全仓仍无对应 CSS 规则（布局由 inline style 承担）；沿用 R1/R2 rev1 记录，纯样式清理项不修。
- `NavigatorModePane.tsx:26-33` 同时使用 `hidden={!active}` 与 inline `display: none/flex`：可见性等价，且 `NavigatorModePane.test.tsx` 双向断言两者，非冗余守卫，维持现状。
- `ChangesTreePanel.tsx:260` 的 `label="Resize changes navigator"` 属 pre-existing 硬编码英文，非本轮引入，不扩大范围。
- 移除的 `FileNavigatorShellProps` / `ChangesTreePanelProps` 类型导出经全仓检索零外部引用，类型仍在本文件内部使用，属正常死导出清理。
- `PluginsPanel.tsx:115` JSDoc「常驻挂载」与加载期空表分支：代码内 `:795` 已明示「仅加载期空表由上方 LoadingRow 分支整体替换」，非失效注释；`navigatorMode` 类型为 `'tree' | 'list' | 'search'` 三值完备，`changesNavigatorMode` 四/三值合取 `!== 'outline'` 与旧 else 分支等价，`NavigatorModePane` 在四面板均有生产入口、无死接线。
- `docs/root-cause-to-close/2026-12/progress-2026-12-24-214751.md` 属文档范围，本 scope 不审，留 P5 同步。

## 结论

- 需修复项：0
- critical/high/medium/low：0 / 0 / 0 / 0
