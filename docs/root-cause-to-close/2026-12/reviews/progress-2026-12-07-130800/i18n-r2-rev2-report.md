## 范围

- scope：i18n
- phase：r2
- rev：2
- 文件：`adlo/frontend/src/app/i18n/en-US/plugins.ts`、`adlo/frontend/src/app/i18n/zh-CN/plugins.ts`（本轮只看 rev2 快照 + 工作区源码）。判定链代码 `PluginsPanel.tsx` 归 plugin-tree scope，本报告只审文案本身与「文案是否仍出现在不该出现的场景」。
- 未运行测试套件；删除性推演 + 键集/占位符逐项对照。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- R1 F1（占位原因判定顺序导致文案与事实相反）在 R1 已关闭；本轮核对 rev2 未回退：字典中 `pluginPlaceholderDisabled` / `NoPanel` / `NoGrant` 三条文案仍在，且 `PluginsPanel.tsx` 的判定顺序（先 `!panelEntry` → `no-panel`，再 `disabled` → `disabled`，再 `no-grant`）使三条各自只在语义成立场景出现。
- R1 键集复核：中英各 88 键、键名一一对应、无重复、唯一占位符 `{reason}` 两侧一致；rev2 字典 diff 与 rev1 逐字一致。

## 新增发现

- 无。rev2 该 scope 的两份字典快照与 rev1 相同，不存在修复引入的回归或新增文案漂移。

## 记录不修

- `pluginPlaceholderNoGrant` 在插件 tab 未激活（`active === false`）时也可能落到该分支，显示「尚未获得授权」是假因；但 `PluginsPanel` 位于 `RightPanel.tsx` 的 `hidden` 容器内不可见，判定逻辑归 plugin-tree scope，沿用 R1 记录。
- 被删键（`pluginDetailStatus`、`pluginSummaryVersionDomain`、`pluginDomain*` 等 11 个）在中英字典均已移除，全仓 `src/**` 零引用，无残留；无新增「域 / domain」类展示词。

## 结论

- 需修复项：0
- critical/high/medium/low：0 / 0 / 0 / 0
