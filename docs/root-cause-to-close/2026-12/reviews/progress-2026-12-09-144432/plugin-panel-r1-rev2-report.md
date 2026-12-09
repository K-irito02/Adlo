## 范围

- scope：plugin-panel
- phase：r1
- rev：2（定向复核 rev1 三项 finding 的修复）
- 依据：`manifest-r1-rev2.md` + 本 scope 的 `*-r1-rev2.diff`（9 个 owner 文件，只看 rev2 快照；未跑 `git diff/log/show`）
- 审查文件（9）：`PluginList.tsx`、`PluginTree.tsx`、`PluginsPanel.tsx`、`PluginsPanel.test.tsx`、`en-US/plugins.ts`、`zh-CN/plugins.ts`、`plugin-panel-shell.test.ts`、`plugin-panel-row-details.test.ts`、`files-panel-core.css`
- 只读上下文（未产出 finding）：`FlatEntryList.tsx`、`CustomScrollArea.tsx`、`cssRules.ts`、`tree-shared.css`、`file-tree-core.css`、`file-tree-browser.css`、`files-panel-list.css`、`tokens.css`、`base.css`、`PluginSearchMode.tsx`、`PluginTree.test.tsx`、`plugin-panel-tree-reuse.test.ts`、进度文件
- 未运行测试套件（含单文件）；判断测试有效性用删除性推演（读用例 + 读实现）。未启动 dev server / 浏览器 / CDP，未占用端口（复用进度文件的 `ui-probe` 证据）。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- **F1（medium，空表 4px 溢出）已关闭。**
  - 代码与声明一致：`files-panel-core.css:632-634` 落地 `.adl-plugin-flat .adl-filetree:empty { padding-bottom: 0 }`，选择器特异性 (0,2,1) 高于 `file-tree-core.css:4-11` 的 `.adl-filetree { padding: 0 0 var(--space-1) }`，且无更晚/更高特异性的 padding 覆盖（全表仅 `files-panel-core.css:624` 的 `padding-left: 0` 同族规则）。
  - `:empty` 确实命中：`FlatEntryList.tsx:183-186` 的 `<ul className={ulClass} role="tree">` 在 `entries=[]` 时无任何子节点（哨兵只在 `visibleEntries.length < entries.length` 时渲染，`FlatEntryList.tsx:238-245`；`0 < 0` 为假）。空 `ul` 的 `margin` 已被 `file-tree-core.css:3-11` 归零，`base.css:10-14` 全局 `border-box`，故 `--fill` 提示 `min-height:100%`（= 滚动层内容盒 `H-8`）加空 `ul` 0 高与容器上下 4px 内距，正好 `scrollHeight = clientHeight`，与 F1 的推导一致。
  - 锁会红：`plugin-panel-shell.test.ts:84-90` 用 `exactRuleBody(filesPanelCss, '.adl-plugin-flat .adl-filetree:empty')`；删掉该规则 → `exactRuleBody` 返回 `null`（`cssRules.ts:93-111`）→ `.toContain` 抛错变红。附带锁也有效：`:72-82` 用 exact 选择器锁 `--fill` 的四条声明（删规则即红）；`PluginsPanel.test.tsx:146-148` 断言空态 `<p>` 带 `adl-plugin-tree__empty-hint--fill`（删 `PluginList.tsx:316` 的类即红），补上了 rev1「只锁 CSS、不锁 JSX 接线」的缺口。
  - 真实渲染证据在进度文件 `:125-127`（browser mode 注入真实类结构：空 `ul` `padding-bottom` 由 4px → 0，`scrollHeight=clientHeight=400`、`overflow=0`）。本次为纯布局改动、不涉及亮暗 token，单主题取证符合要求。
- **F2（low，行末槽注释「同一位置」过期）已关闭（3 处命名位置全部更新，措辞与实现相符）。**
  - 实现：`files-panel-core.css:577-582` 与 `:769-771` 均为 `right: calc(var(--space-2) - var(--space-3))`（= -4px，`tokens.css:19-21`：8 − 12）。槽右缘 = 行右缘 − `space-3`，故按钮右缘 = 行右缘 − `space-2`，与分类动作（`files-panel-core.css:492-497` 的 `right: var(--space-2)`）同线；状态点仍 `margin-right: 0` + 槽 `justify-content: flex-end`，右缘 = 行右缘 − `space-3`，即比按钮左 4px。与进度 `:45-53` 的 CDP 实测 `headerButtonRight=172 / nestedButtonRight=172 / pluginButtonRight=172 / pluginSlotRight=168` 一致。
  - 注释：`files-panel-core.css:464-466`、`:738-741`、`:766-768`、`:572-576`、`PluginList.tsx:119-124`、`PluginTree.tsx:214-216` 均已改为「按钮右缘按分类行动作线对齐，比状态点外移 `space-3 - space-2`」，不再出现「同一位置 / 叠放在同一位置」。
  - 锁会红：`plugin-panel-row-details.test.ts:128-138` 与 `:88-95` 直接断言两条规则的 `right: calc(var(--space-2) - var(--space-3))`；回退成 `right: 0` 时 `exactRuleBody` 仍命中规则体、`toContain` 失败变红（不是「找不到规则」式的空断言）。
- **F3（low，PluginsPanel 空态注释「滚动区顶部」过期）已关闭。**
  - `PluginsPanel.tsx:823-824` 现为「空态提示由 PluginList 铺满滚动区并居中；分类以分隔行呈现，墓碑行与目录模式同源、固定挂在默认分类分组里」。逐句核对：`--fill` 规则见 `files-panel-core.css:1350-1360`；列表模式固定传 `groupByCategory`（`PluginsPanel.tsx:836`）并以 `kind: 'separator'` 输出分组行（`PluginList.tsx:237-263`）；墓碑只挂 `DEFAULT_PLUGIN_CATEGORY`（`PluginList.tsx:240-241`）。三句均与代码相符。

## 新增发现

- 无。

## 记录不修

- `plugin-panel-row-details.test.ts:28` 的「状态点与「更多操作」叠在同一个 18px 槽里，右边缘与 `.adl-filetree__count` 对齐」可再清晰一点：只有状态点右缘与计数同线（168 = 168），「更多操作」按钮右缘按本项修复已外移到分类动作线（172）。该句主语可读作「状态点」，且同用例断言（槽 18px + `justify-content: flex-end`）只覆盖状态点；权威几何描述在 `files-panel-core.css:464-466`（已更新且正确），故不列入主表。若后续再动这段注释，建议拆成「状态点右缘 = 计数；按钮右缘 = 分类动作线」。
- `files-panel-core.css:572`、`:766` 的「绝对定位铺满槽」与 `PluginList.tsx:119`/`PluginTree.tsx:214` 的「共用同一块 18px 行末槽」属既有措辞：按钮宽 22px、右缘外移 4px 后并不「填满」18px 槽（此前也向左溢出），但同句都紧接「不改变行宽 / 不占额外布局宽度」的正确行为说明，不构成事实错误；属可选措辞收敛。
- `plugin-panel-shell.test.ts:60` 用例名仍只说「spacing」，本轮在其中有 `text-align` 断言（标题少承诺、未多承诺），rev1 已记录，可选改名。
- `adl-plugin-tree__empty-hint--fill` 修饰类名沿用 tree BEM、实际只用于列表模式（`PluginList.tsx:316`）；命名一致性属可选优化，不新增第三套 fill 变体（rev1 已记录三种 fill 写法，维持现状）。
- F1 的注入取证 `scrollHeight=clientHeight=400` 与 `.adl-multitree-scroll` 的 `contain-intrinsic-size: auto 400px`（`file-tree-browser.css:1-9`）数值巧合；若后续再取同类证据，建议同时打印 `getComputedStyle(box).contentVisibility` 或选择实际可见的运行时容器，避免在 `content-visibility` 跳过的盒子上得到恒等值。本轮不影响结论：`:empty` 归零 + 空 `ul` 无其它高度来源的静态推导已独立证明 `scrollHeight = clientHeight`。

## 结论

- 需修复项：0
- critical/high/medium/low：各 0 / 0 / 0 / 0
