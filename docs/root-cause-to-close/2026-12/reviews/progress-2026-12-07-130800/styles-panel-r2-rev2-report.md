## 范围

- scope：styles-panel
- phase：r2
- rev：2
- 文件：`manifest-rev2.md` §styles-panel（11）全部 `*-rev2.diff` 快照 + 工作区源码；未审 `docs/**`。
- 实跑（单文件级）：`plugin-panel-primary.test.ts`、`plugin-panel-row-details.test.ts`、`plugin-panel-shell.test.ts`、`plugin-panel-tree-reuse.test.ts`、`file-tree-lines.test.ts`、`sticky-workspace-headers.test.ts` 共 47 条全绿（`node scripts/run-vitest.mjs run …`）。未起 dev server，无遗留进程、无占用端口。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- R1 六条 finding（F1 状态点 `margin-right`、F2 四处选中竖线口径、F3 图标槽尺寸、F4 原型默认变体、F5 列表内距、F6 状态点/标题一致性）均已在 R1 记录为已关闭；本轮只核对它们**未被 rev2 改动回退**：`files-panel-core.css` 列表/树状态点仍 `margin-right: 0`、`plugin-panel-row-details.test.ts` 仍双断言、`plugin-panel-tree-reuse.test.ts` 仍用 `exactRuleBody` 断言完整内距，无回退。
- 本轮 rev2 的 styles diff 相对 rev1 只新增了两段注释（`file-tree-core.css` 终端树选中块、`plugin-panel-shell.test.ts` 段头契约用例）与 `files-panel-core.css` / `browser-tree-entry.css` 的措辞微调；下面两条新发现都出自这两段新注释。

## 新增发现

### F1 [severity: low] [category: 文档]

- 位置：`adlo/frontend/src/styles/regions/rightpanel/file-tree-core.css:144`
- 描述：新注释两处与实现不符。① 把终端树选中的顶层文件夹描述为「活动标签所属工作区」，但选中由**用户点击**写入 `terminalNavigatorActiveWorkspaceId`。② 称终端段头「自带 … 与吸顶重置」，而终端树从未启用吸顶。
- 证据：`MultiWorkspaceTerminal.tsx` 注释明写「由用户点击写入 store … 而不是由活动标签推断」；吸顶的 `position: sticky` 全部挂在 `--sticky-headers` 变体下，终端树只渲染 `adl-multitree--terminal`。
- **已修复**：改为「用户点击选中的分组，不由活动标签推断」，并删去「吸顶重置」。

### F2 [severity: low] [category: 文档]

- 位置：`adlo/frontend/src/styles/plugin-panel-shell.test.ts:57-58`
- 描述：用例注释称顶层分类段头「吸顶、不透明底、悬停让位计数都由文件面板那份规则提供」，前两项不成立——插件目录树用 `CustomScrollArea` 且未加 `--sticky-headers`。
- 证据：`PluginTree.tsx` 为 `CustomScrollArea shellClassName="adl-multitree"`；吸顶与不透明底只在 `file-tree-browser.css` 的 `--sticky-headers` 选择器下生效。
- **已修复**：改为「段头结构、内距与悬停让位复用文件面板规则」，并注明吸顶/不透明底只在文件、变更树启用。

## 记录不修

- `plugin-panel-row-details.test.ts:150-151` 用例注释「3px 竖线 + 灰底，三者语义一致」应为四处（含终端），沿用 R1「描述性措辞、非排他断言」的记录不修决定。
- 级联真实效果已由主代理在 R1 用 CDP 实测（亮暗两套行高/内距/计数右缘），本轮 CSS 仅措辞与新增选中块，无需重采。

## 结论

- 需修复项：0（F1/F2 已于本轮修复）
- critical/high/medium/low：各 0 / 0 / 0 / 0
