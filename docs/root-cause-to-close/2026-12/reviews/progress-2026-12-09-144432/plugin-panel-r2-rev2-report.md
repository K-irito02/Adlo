## 范围

- scope：plugin-panel
- phase：r2
- rev：2
- 依据：`manifest-r2-rev2.md` + 本 scope 的 9 个 `*-r2-rev2.diff`（base `5b557c241`；累计快照，只看本轮快照，未运行 `git diff/log/show`）
- 审查文件（9）：`PluginList.tsx`、`PluginTree.tsx`、`PluginsPanel.tsx`、`PluginsPanel.test.tsx`、`en-US/plugins.ts`、`zh-CN/plugins.ts`、`plugin-panel-shell.test.ts`、`plugin-panel-row-details.test.ts`、`files-panel-core.css`
- 只读上下文（未产出 finding）：`tree-shared.css`（`.adl-empty-hint` / `--fill` 基线）、`PluginSearchMode.tsx`、`styles/testing/cssRules.ts`、`tokens.css`
- 未运行测试套件（含单文件）；测试有效性用删除性推演判断。未启动 dev server / 浏览器 / CDP，未占用任何端口。
- 本轮 rev 内实际变动（与 `*-r2-rev1.diff` 逐行比对）：`PluginList.tsx` 仅 prop 注释 1 行；`files-panel-core.css` 仅 `--fill` 规则删除 `text-align: center` 1 行；`plugin-panel-shell.test.ts` 仅删除 1 条 `text-align` 断言。其余 6 个文件与 rev1 逐字节相同。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1（`emptyHint` prop 注释与实现相反）→ **已关闭**。
  - 现注释（`PluginList.tsx:46`）：「一条插件都没有时独占列表滚动区的空态提示（水平与垂直居中）。」
  - 与实现逐句相符：列表模式仅 `entries.length === 0 && emptyHint` 时渲染该提示，类名含 `--fill`（`PluginList.tsx:315-319`）；规则 `files-panel-core.css:1350-1359` 为 `min-height: 100%` + `display: flex` + `align-items: center` + `justify-content: center` + `margin: 0`，两轴居中成立；水平逐行居中由 `.adl-empty-hint` 基线（`tree-shared.css:234`）与两段规则（`files-panel-core.css:1347`）双重提供。空表时残留的空 `<ul>` 已由 `.adl-plugin-flat .adl-filetree:empty { padding-bottom: 0 }`（`files-panel-core.css:632-634`）归零，故「独占滚动区」成立；目录模式的同一提示仍只挂两段选择器、不加 `--fill`（`PluginTree.tsx:488`），不会把整棵树撑高。
- 修复未引入回归：
  - 删除 `--fill` 规则内的 `text-align: center` 不改变计算值：基线 `.adl-empty-hint` 已是 center，且 `.adl-empty-hint.adl-plugin-tree__empty-hint`（(0,2,0)，同文件更早）同样声明 center，恒压过基线；`--fill` 块只保留布局属性，语义与 `tree-shared.css:240`「水平居中仍由基线承担」的既有契约一致。
  - 对应断言已移除，`plugin-panel-shell.test.ts:72-81` 仍锁 `min-height`/`align-items`/`justify-content`；`text-align` 覆盖保留在同文件 `:64-69`（两段规则）。删除性推演：去掉 `--fill` 的两轴居中 → `:78-80` 三条断言变红；把两段规则的 `text-align` 改回 `left` → `:69` 变红。
  - `PluginsPanel.test.tsx:141-149` 仍在组件层锁 `adl-plugin-tree__empty-hint--fill` 类名接线，组件/CSS 两侧契约成对。
- R1 rev2 三项修复（空表 4px 溢出 / 行末槽注释 / PluginsPanel 空态注释）在本轮快照中未回退，逐条复核通过。

## 跨 scope 清理确认（其他审查者请求）

- `files-panel-core.css:1353-1359` 的 `.adl-empty-hint.adl-plugin-tree__empty-hint.adl-plugin-tree__empty-hint--fill` 已不再声明冗余 `text-align: center`。
- `plugin-panel-shell.test.ts:72-81` 已同步删除该条断言，测试未留下对已删声明的引用。

## 新增发现

- 无（无回归，无新的注释/文案/测试漂移）。

## 记录不修

- `files-panel-core.css:1353` 选择器仍三段 (0,3,0)：中间 `.adl-plugin-tree__empty-hint` 对级联无作用，两段即可（同特异性后置即可压过 `:1344` 两段规则），改动需同步 `plugin-panel-shell.test.ts:74-77` 的 exact 选择器锁；纯过度特异性，不改变行为。
- `files-panel-core.css:1347` 两段规则的 `text-align: center` 现已与基线同值（`tree-shared.css:234`），按本次删 `--fill` 的同标准也属冗余声明；但它承担目录模式的对齐契约并由 `:69` 锁定，删除会让用户反馈的回归失去唯一断言，保留。
- `plugin-panel-shell.test.ts:60` 用例名只说 spacing、体内含 `text-align` 断言（标题少承诺，rev1/rev2 已记录），可选改名。
- `files-panel-core.css:906` 的 `line-height: 1.5` 与 `body` 继承值相同，属显式对齐基线，保留。

## 结论

- 需修复项：0
- critical/high/medium/low：各 0 / 0 / 0 / 0
