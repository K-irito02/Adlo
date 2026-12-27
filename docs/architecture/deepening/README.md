# 架构加深

活动进度入口是 `docs/architecture/deepening/current/<round>/`。后台只有活动轮次和待执行的审查快照，已结算的内容统一放在 [审查与取证中心](../reviews/README.md)；不复制历史轮次到当前目录。与根因进度分开，共用工具不影响记录边界。

## 活动轮次

尚未结算时不列历史记录。进行中的轮次按 [当前轮模板](./current/_template.md)更新 [轮次索引](./current/README.md) 和本表；结算后迁回审查归档并从这里移除。

| 轮次 | 状态 | 入口 | 过程证据 |
| --- | --- | --- | --- |
| — | 无 | 等待新轮次按模板创建 | — |

## 规则与入口

- 候选来源只有 [机会台账](../reviews/reusable-ledger.md)；状态和锚点用当前源码/ADR 重新确认。流程及必须交付在 [架构加深技能](../../../.agents/skills/architecture-deepening/SKILL.md)。
- 进行中文件用 `current/<round>/progress-YYYY-MM-DD-HHmmss.md`，待执行审查用该轮 `reviews/<progress-stem>/`；可更新 [进度索引](../reviews/deepening-progress.md)使之可发现。当前索引只由 `pnpm --dir adlo run docs:index -- --root docs/architecture/deepening/current --month <round>` 生成对应轮次的 `README.md`，不直接手改。
- 结算时按技能运行 [归档命令](../../../adlo/scripts/archive-review-reports.mjs)，把同一份历史文件纳入 `reviews/`，包括轮次文档、当前 `scope-manifest.json` 以及 `reviews/<progress-stem>/` 下报告；以 [P6 门禁](../../../adlo/scripts/check-review-gate.mjs)验证后再删 staging 快照。既有报告和 HTML 不删、不改内容；新索引在审查中心登记。
- 根因进度仍由 `docs/root-cause-to-close/<YYYY-MM>/` 单独管理；`docs:index` 仅对根因使用旧 `--month <YYYY-MM>` 自动索引，不用它给架构历史按月份新造目录。
