# 架构加深：<round>（新模板）

> 摘要：<用一句话说明本轮要解决的架构问题与确认的候选>

- 路径：`docs/architecture/deepening/current/<round>/`，本记录是单一执行进度。
- 候选来源：`docs/architecture/reviews/reusable-ledger.md`；只从此处选择并记回台账。

## 范围与候选

| 台账 ID | 候选 | 当前状态 | 接缝与未覆盖范围 | 证据 / ADR |
| --- | --- | --- | --- | --- |
| <B-ID> | <问题> | 待处理 / 进行中 / 待确认 / 已完成 | <可验证边界> | <链接> |

## 决策与执行门槛

记录用户决定的取舍及仍未证实假设；候选 ≥2 且用户要比选时，按 [报告格式](../../../../.agents/skills/architecture-deepening/references/scan-and-html.md)先在 `docs/architecture/reviews/<date>-<slug>/` 建正式报告、计划与状态，由主索引登记。小范围直接执行也写清范围与验证依据。未经用户选择的候选只留提案或纳入已确认范围，不在此阶段擅改业务代码。

## 验证与审查

逐项记录实际执行、结果与错误处理；涉及回归时指明真实 bridge、服务端或原生窗口边界，不以单测代替双端。双轴审查状态、风险和原派发是 [审查执行规则](../../../../.agents/skills/architecture-deepening/references/dual-axis-review.md)，审查报告暂存在本轮的 `reviews/<progress-stem>/`；审批、终态和可重试范围按进度写清。

## Phase 5–6 收口

- 十类变更的同步结论与修改文件：参考 [同步规则](../../../../.agents/skills/root-cause-to-close/references/p5-docs-sync.md)，本技能以 [收口细则](../../../../.agents/skills/architecture-deepening/references/phase5-6-closeout.md)为准。
- 结算时将最终 R1/R2 与同轮记录归入审查中心，回写台账和[进度索引](../../reviews/deepening-progress.md)，按实际输出确认归档和门禁。
- 剩余风险、保留文件及未执行事项；只有完成并确认后才置已完成，不能把占位内容当历史报告。
