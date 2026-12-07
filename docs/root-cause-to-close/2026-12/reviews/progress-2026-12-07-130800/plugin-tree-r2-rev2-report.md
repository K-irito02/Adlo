## 范围

- scope：plugin-tree
- phase：r2
- rev：2
- 文件：`manifest-rev2.md` §plugin-tree (30) 全部 `*-rev2.diff` 快照 + 工作区源码；未审 `docs/**`，未复核 rev1 快照。
- **快照时效说明**：`.review-diffs/*-rev2.diff` 的镜像哈希（`index` 行）早于 R1 本轮实际落地的修复——`TreeNodeRow.tsx`、`fileTree.utils.ts`、`MultiWorkspaceTreeShell.tsx`、`SectionTreeShell.tsx`、`PluginList.tsx`、`PluginsPanel.tsx`、`pluginTreeModel.ts`、`usePluginTreeDnd.ts`、`usePluginTreeDnd.test.tsx` 的 `git hash-object` 均与快照右端不一致（快照生成于 02:41，修复落盘于 04:1x–04:3x）。故本轮以**工作区源码**为终审对象，快照仅用于定位改动面。
- 实跑（单文件级，未跑全量）：`PluginList.test.tsx`（4 通过）、`usePluginTreeDnd.test.tsx` + `fileTree.test.tsx`（19 通过）、`PluginTree.test.tsx` + `SectionTreeShell.test.tsx` + `FlatEntryList.test.tsx`（30 通过）、`PluginsPanel.test.tsx`（58 通过）。未起 dev server，无占用端口。另在 `$env:TEMP\opencode` 下用 jsdom 复算「重复 key 的实际渲染」，不改源码。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- 上一轮（R1 rev2）结论为零问题，本轮不复述其 6 条修复；仅对「本轮修复引入的回归 / R1 漏看的新增」定向核对，结论见「新增发现」。

## 新增发现

### F1 [severity: low] [category: 测试]

- 位置：`adlo/frontend/src/app/features/plugins/__tests__/PluginList.test.tsx:112-129`（重点 `:125`）、`adlo/frontend/src/app/features/plugins/PluginList.tsx:198`
- 描述：R1 为 F6（分隔行 key 撞车）新增的「同名分类不撞 key」用例**无法抓住回退**。它只断言分隔行文本序列为 `['同名','同名']` 且两个插件行都出现；而把 key 改回 `sep:${path}`（两个同名分类 → 两行 key 都是 `sep:同名`）后，React 仍会把两条 `<li>` 都渲染出来（只打印 `Encountered two children with the same key` 警告，不失败、也不丢行）。因此删掉 F6 的 key 修复，本用例依旧全绿。
- 证据：jsdom + React 19 复算（`$env:TEMP\opencode\dupkey-groups-probe.mjs`，复刻 PluginList 分组形状 `sep/row` 序列）：输出 `SEPARATOR_ORDER: ["同名","同名"]`、`HAS_A: true`、`HAS_B: true`、`DUPLICATE_KEY_WARN: true`——即重复 key 下两条分隔行与两行插件全部存在，唯一差别是一条 console 警告。
- **已修复**：用例改为 `vi.spyOn(console, 'error')`，断言「没有包含 `same key` 的警告」；注释也改成 key 的真实作用（避免 reconcile 错配，而非首渲染丢组）。删除性推演：把 key 改回 `sep:${path}` 后该用例变红（已实跑，4 条中 1 条失败）。

### F2 [severity: low] [category: 文档]

- 位置：`adlo/frontend/src/app/features/plugins/PluginsPanel.tsx:770`；`adlo/frontend/src/app/features/plugins/pluginTreeModel.ts:49-54`
- 描述：（1）`PluginsPanel.tsx:770` 注释仍写「目录模式为**吸顶**分类树」，但目录模式顶层是 `SectionHeader` 段头，`PluginTree` 不经 `SectionTreeShell`、`stickyHeaders` 无从开启，`files-panel-core.css` 也无 `position: sticky`。（2）`pluginTreeModel.ts:49` 写「有意改了两处」其下却列 4 条，且「默认分类最前」「自环跳过」改造前就已存在。
- 证据：`PluginTree.tsx:366-427` 外层为 `div.adl-plugin-tree` + `CustomScrollArea(shellClassName="adl-multitree")`；`grep sticky` 在 `files-panel-core.css` 零命中。
- **已修复**：`:770` 改为「分类树（段头 + 段内层级行）」；`pluginTreeModel.ts` 去掉计数，改为逐条标注「差异之一 / 差异之二」。

## 记录不修

- `TreeNodeRow.tsx:112-116` 采用「恒定 `aria-label={expandLabel}` + `aria-expanded` + 随状态切换的 `title`」。`title` 会作为该按钮的可访问描述（description）暴露，故展开态读屏可能读成「展开分类，折叠分类，已展开」。核对结论：这与仓库明文约束一致（「使用状态属性时名称必须恒定」），且 `SectionHeader`（R1 已关闭 F3）用同一写法，属既定模式，不单列为需修复；若日后要消噪，可考虑只在 `<li role="treeitem">` 上保留 `aria-expanded`、按钮回退为状态切换名，但那是跨面板统一决策，留 P5/后续评估。
- `SearchResultsTree.tsx:167-169` 的片段开关仍用「随状态切换的 `aria-label` + `aria-expanded`」，违反仓库 a11y 约束；但该文件不在本轮 manifest 归属内（属预存、非本 scope 改动），记此供主代理知会。
- `PluginList.tsx` 的扁平分组把「默认分类直属插件」排在「默认分类的子目录组」之前，而目录模式中默认分类的直属插件行排在子目录行之后——切换模式时这两类行的相对上下序会翻转。属「树摊平成分组列表」的固有取舍，R1 注释的「组序与段序同源」仍成立（分组序列确为 DFS 前序）；仅注释里「切换时不跳位」属强表述，已在 F2 同批提示，不单列行为缺陷。
- `pluginTreeModel.ts:53`「分类内插件按 `categoryOrder` 排序」只描述插件子集、与混合序列语义不冲突（plugin-stores scope 已记同一句，留此确认不必改）。
- `PluginList.tsx` 同时把 `baseClassName` / `rootClassName` 设为同一字符串，根节点重复类名（无害，rev1 已记录）。

## 结论

- 需修复项：0（F1/F2 已于本轮修复）
- critical/high/medium/low：各 0 / 0 / 0 / 0
