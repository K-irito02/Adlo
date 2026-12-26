# 架构加深进度 — YYYY-MM-DD HH:mm:ss

> 用法：复制本文件到 `docs/architecture/deepening/YYYY-MM/progress-YYYY-MM-DD-HHmmss.md`。
> 本目录只存 `architecture-deepening` 进度与审查报告归档，不复用 `docs/root-cause-to-close/`。
> 每阶段完成立即落盘；数字只从命令输出复制，不凭记忆。
> 状态值：`待处理 → 进行中 → 待用户确认 → 已完成`；`已完成` 只在用户确认后标。
> 月份索引 `README.md` 由 `pnpm --dir adlo run docs:index` 生成，不要手改；摘要从下面这行取。

> 摘要：<一句话，写进月份索引表；合并冲突时重跑 docs:index 即可恢复>
> 轮次报告：`docs/architecture/reviews/YYYY-MM-DD-<slug>/README.md`
> 台账：开始 open <n> → 结束 open <n>（`docs/architecture/deepening/BACKLOG.md`）

- P3→P4 用户批准：<是（YYYY-MM-DD）| 不需要（用户已明确授权直接收尾）>

## 候选与落地

| 编号 | 台账 ID | 标题 | 强度 | 依赖类型 | 状态 | 落地提交 |
| --- | --- | --- | --- | --- | --- | --- |
| C1 | B-<n> | <候选标题> | Strong / Worth exploring / Speculative | in-process / local-substitutable / ports & adapters / mock | 待处理 / 进行中 / 已落地 / 已否决 | |

> 编号统一用 `C1…Cn`（HTML 显示 `01…N`）；旧进度里的 `D1…Dn` 只是历史别名。

## 事项（每个选中机会一项）

### [ ] C1：<简述>

- 状态：待处理 / 进行中 / 待用户确认 / 已完成 | 类型：depth / seam / locality / performance / resource / tradeoff
- 决策（grilling 已定）：
- 规格 / 工单（Matt 流程）：
- 接缝与测试策略：
- TDD 证据（red → green 命令 / 结果，或无法先红的证据）：
- 代码导航（`codegraph_explore` 查询 / 直接 read 原因）：
- 性能 / 资源证据（基线 / 测量命令 / 环境 / 改前→改后）：
- 落地提交 / 关键文件：
- 验证：
  - 命令：
  - 输出汇总行（原样粘贴，勿改写）：
  - 时间：

## Phase 4 双轴审查

- 固定点：`<base>`；scope：`<scope>`（单 scope 或多 scope）
- 候选 → 提交 → 关键文件映射：见上表与轮次 README
- R1（正确性 / 规格双轴）：
  - rev1：Standards `<no actionable defects | 需修复 N>`；Spec `<all N candidates meet their cards | 需修复 N>`
  - 修复提交：…
  - 收口 revN：Standards `no actionable defects`；Spec `all <N> candidates meet their cards`
- R2（清理 / 冗余防御双轴）：
  - rev1：…
  - 收口 revN：…
- 记录不修（optional，理由）：
- 门控：`check-review-gate --phase exit` OK / 阻塞原因
- 审查报告归档（P6）：`docs/architecture/deepening/YYYY-MM/reviews/<progress-stem>/`（最新 R1 / R2 报告 + `scopes.json`）
- 最终门禁：`check:changed`（files / tests）＋ Rust fmt/clippy/lib

## 台账回写与域封存（Phase 5 强制）

- 本轮候选：`scheduled` → `landed @<commit>` / `rejected（理由）`；未入选保持 `open` 并更新「最近核验」；`open` 超 90 天 → `stale`。
- 域覆盖表：更新「最近扫描 / 结论」（`docs/architecture/deepening/BACKLOG.md`）。
- 封存：某域 `open=0` 且最近候选的「after 验证」跑过 → 记 `sealed @<commit>` + 重开触发器（新需求 / ADR 变更、模块 churn > 20%、实测回归）。
- 本轮未入选的延后项：**必须**进台账（不许只写「其它已核查」散文）。

## Phase 5 文档同步（10 类表态）

| 类别 | 表态 | 落点 |
| --- | --- | --- |
| 规则 | 需要 / 无需 | |
| 技能 | 需要 / 无需 | |
| 治理 | 需要 / 无需 | |
| 领域模型 | 需要 / 无需 | |
| 根文档 | 需要 / 无需 | |
| 架构 / 开发 / 分析 | 需要 / 无需 | |
| 设计 / 运维 | 需要 / 无需 | |
| 沉淀 | 需要 / 无需 | |
| 工程基线 | 需要 / 无需 | |
| 本技能归档 | 需要 / 无需 | |

## Phase 5 待办台账（Phase 4 发现、留待 P5）

| 来源 | 文件:行 | 修法 | 状态 |
| ---- | ------- | ---- | ---- |
| F1   |         |      | 待处理 |

## Phase 6 清理与提交

- 审查报告归档：`node adlo/scripts/archive-review-reports.mjs --progress docs/architecture/deepening/YYYY-MM/progress-<...>.md --cleanup`；`node adlo/scripts/check-review-gate.mjs --phase p6 --progress <progress.md>` OK
- 轮次目录（入库归档，不删除）：`docs/architecture/reviews/YYYY-MM-DD-<slug>/`（`architecture-review.html`、`README.md`、`plan.md`）
- 快照 / 临时日志 / 探针产物：已清理项与保留项
- 提交：`<subject>`（本地未推送；最终 hash 只在会话总结中报告）
