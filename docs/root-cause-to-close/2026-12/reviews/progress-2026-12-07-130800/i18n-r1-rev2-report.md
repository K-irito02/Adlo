## 范围

- scope：i18n
- phase：r1
- rev：2
- 文件：`adlo/frontend/src/app/i18n/en-US/plugins.ts`、`adlo/frontend/src/app/i18n/zh-CN/plugins.ts`（本轮只看 rev2 快照 + 工作区源码）；判定链代码 `PluginsPanel.tsx` 归 plugin-tree scope，本报告只审文案本身与「文案是否仍会出现在不该出现的场景」。
- 未运行测试套件；用例有效性用删除性推演。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1 已关闭：`PluginsPanel.tsx:943-954` 的占位原因判定已改为先判结构性原因——`!selected.panelEntry ? 'no-panel' : selected.status === 'disabled' ? 'disabled' : 'no-grant'`。因此 `pluginPlaceholderDisabled` 只在「有 `panelEntry` 且被禁用」时出现，「已禁用但无面板」的插件改走 `pluginPlaceholderNoPanel`，文案不再与事实相反。
  - 回归保护核对：`PluginsPanel.test.tsx:768-796` 新增两条用例——`status:'disabled' + panelEntry:null` 断言显示 `pluginPlaceholderNoPanel` 且**不**显示 `pluginPlaceholderDisabled`；`status:'disabled' + panelEntry:'panel/index.html'` 断言显示 `pluginPlaceholderDisabled`。删除性推演：把判定顺序改回「先判 disabled」，第一条用例立即变红。
  - 文案语义核对（本 scope 负责）：`pluginPlaceholderDisabled`（中「启用后显示它自己的界面。」/ 英「Enable it to show its own interface.」）在该分支下成立（有 `panelEntry`）；`pluginPlaceholderNoPanel`（「没有提供面板界面」）对应 `panelEntry` 为空；`pluginPlaceholderNoGrant`（「尚未获得『panel.ui』授权」）对应 `panelEntry` 存在、非 disabled 且缺 `panel.ui` 授权。三者在新的判定顺序下各自只在语义成立的场景出现。
  - 键集与占位符：中英各 88 键、键名一一对应、无重复、无占位符差异（唯一占位符 `{reason}` 两侧一致）。

## 新增发现

- 无。

## 记录不修

- `pluginPlaceholderNoGrant` 在「插件 tab 未激活（`active === false`）」时也可能落到该分支（`sandboxUrl` 要求 `active && …`），此时显示「尚未获得授权」是假因；但 `PluginsPanel` 位于 `RightPanel.tsx:133-137` 的 `hidden` 容器内，非激活态用户看不到该占位，属不可见瞬态，判定逻辑归 plugin-tree scope，沿用 rev1 记录。
- 被删键（`pluginDetailStatus` 等 11 个）在本快照的中英字典中均已移除，全仓 `src/**` 零引用，无残留。
- 中英文案中无新增「域 / domain」类展示词；`pluginSummaryTrustValue` 等既有措辞未变，语义与 GLOSSARY 一致。

## 结论

- 需修复项：0
- critical/high/medium/low：各 0。
