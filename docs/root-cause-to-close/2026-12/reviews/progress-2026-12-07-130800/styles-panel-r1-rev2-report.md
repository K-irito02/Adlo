## 范围

- scope：styles-panel
- phase：r1
- rev：2
- 本轮只看 rev2 快照（`.review-diffs/*-rev2.diff`）与工作区源码，覆盖 manifest 归属的 11 个文件：
  `styles/{plugin-panel-primary,plugin-panel-row-details,plugin-panel-shell,plugin-panel-tree-reuse}.test.ts`、
  `styles/regions/rightpanel/{browser-tree-entry,file-tree-core,files-panel-core}.css`、
  `features/browser-tree/BrowserTreeEntryFlatList.tsx`、
  `features/browser/__tests__/BrowserPluginBar.test.tsx`、`features/center/__tests__/CenterBrowserView.test.tsx`、
  `prototype/plugin-detail/index.html`。
- 未运行测试套件；测试有效性用删除性推演（对照 `styles/testing/cssRules.ts` 的 `ruleBody` 子串 / `exactRuleBody` 精确语义）。未起 dev server、未跑 `ui-probe`。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1 已关闭：`files-panel-core.css:725-733` 列表侧 `.adl-plugin-list__status` 现为 `margin-right: 0`；`plugin-panel-row-details.test.ts:97-108` 同时用 `exactRuleBody` 断言树侧 `.adl-plugin-tree__status` 与列表侧 `.adl-plugin-list__status` 的 `margin-right: 0`。删除性推演：把任一处改回 `5px`，对应 `toContain('margin-right: 0')` 立即变红。
- F2 已关闭（本轮补齐）：`browser-tree-entry.css:32-40` 与 `file-tree-core.css:144-151` 已改为「结构同款 / 四处共用同一语义」并按 token 说明差异；本轮把同属这一条的 `files-panel-core.css:457-460`（插件「选中分类」）也改成「灰底（`--bg-hover`，半透明 token）+ 左侧 3px 指示竖线」，不再有「不透明底」这种与 `file-tree-browser.css:88-90` 矛盾的表述。
- F3 已关闭：`files-panel-core.css:681-687` 现如实写「沿用 20px 尺寸，但类名不同、由插件侧显式声明」「两处要一起改：`files-navigator.css` 的 `.adl-filetree__file-icon` 与这里」，并写明「图片本体 14px，比书签 favicon 的 16px 略小」；`plugin-panel-row-details.test.ts:84` 用例注释同步为 14 vs 16。与 `files-navigator.css:334-344`（槽 20px）、`:350-360`（favicon 16px）、`files-panel-core.css:701-705`（图片 14px）逐项相符。
- F4 已关闭：`prototype/plugin-detail/index.html:2` 已是 `data-variant="c"`，`:1288-1289` 兜底为 `params.get('variant') || 'c'` 并注「默认 C… A / B 仅作对照」。
- F5 已关闭：`plugin-panel-tree-reuse.test.ts:44-46` 改用 `exactRuleBody` 并断言完整 `padding: 0 var(--space-3) 0 var(--space-0-5)`。删除性推演：恢复旧值 `… 0 var(--space-1)` 后完整串匹配失败。
- F6 已关闭：`plugin-panel-primary.test.ts:42-54` 标题改为「draws the ok status as a round dot using the success token」，与断言（圆点 + success）一致，并注明「只在一处表达」由 DOM 用例覆盖；`plugin-panel-row-details.test.ts:61-66` 标题降为「leaves no add-plugin-only style behind on category rows」（断言 `__add` 规则为 null），分类行「只有分类菜单」下沉到 `PluginTree.test.tsx:135-148`（断言动作按钮数 = 1、可访问名「分类操作」）。
- 删除核对：`file-tree-core.css` 的空规则块 `.adl-multitree--terminal .adl-multitree-entry {}` 已删，相邻选择器链（`…__header` / `…__tree` / `…__actions`）完整；`pluginDomain.tsx` 整文件删除，全仓 `pluginDomain / pluginDomainLabel / PluginDomainIcon` 零引用，无悬空 import。

## 新增发现

### F1 [severity: low] [category: 文档]（已修）

- 位置：`adlo/frontend/src/styles/regions/rightpanel/files-panel-core.css:457-460`
- 描述：F2 只改了两处注释，同一组里的第三处仍写「不透明底」，而它复用的 `file-tree-browser.css:54-56` 实际是半透明 `var(--bg-hover)`——与同文件「`--bg-hover` / `--bg-active` 是半透明 token」的说明矛盾。
- 证据：`themes.css` 里 `--bg-hover` 为 `rgba(34,34,34,0.06)`（亮）/ `rgba(255,255,255,0.08)`（暗）。
- 已修复：改为「灰底（`--bg-hover`，半透明 token）+ 左侧 3px 指示竖线」。

## 记录不修

- `plugin-panel-row-details.test.ts:151` 的用例注释「3px 竖线 + 灰底，三者语义一致」只列文件 / 插件 + 书签，省略终端且把不同底色 token 统称「灰底」。属描述性措辞、非排他断言（未声称「只有三处」），可顺手统一为「四处结构同款、底色按各自选中语义取值」。
- 级联真实效果已由主代理补 CDP 实测（dev Tauri / CDP 9334 / 1280×800）：亮暗两套下列表行 28px、内距 `0 12px 0 2px`、列表/树状态点与槽、段头计数右缘同为 168px（`margin-right: 0`）。证据记入进度文件。

## 结论

- 需修复项：0（F1 已于本轮修复）
- critical/high/medium/low：各 0 / 0 / 0 / 0
