# 架构加深进度归档

> 本目录只存 `architecture-deepening` 技能的进度与审查报告归档，**独立于** `docs/root-cause-to-close/`（后者只服务 `root-cause-to-close` 技能）。轮次 HTML 报告另存 [`../reviews/<date>-<slug>/`](../reviews/README.md)。

## 约定

- 模板：[`_template.md`](./_template.md)；新会话复制到 `docs/architecture/deepening/YYYY-MM/progress-YYYY-MM-DD-HHmmss.md`。
- 台账：[`BACKLOG.md`](./BACKLOG.md)——候选唯一来源（域覆盖表 + `B-<n>` 机会）；Phase 1 从这里选、Phase 5 强制回写，不许跳过台账现场发明候选。
- 月份索引：`YYYY-MM/README.md` 由 `pnpm --dir adlo run docs:index` 从同目录 `progress-*.md` 生成，不要手改。
- 审查报告归档：P6 用 `node adlo/scripts/archive-review-reports.mjs --progress <progress.md> --cleanup` 落到 `YYYY-MM/reviews/<progress-stem>/`（含 `scopes.json`）；门控用 `node adlo/scripts/check-review-gate.mjs --phase p6 --progress <progress.md>`。
- 候选编号：新进度统一 `C1…Cn`（HTML 显示 `01…N`）；[2026-12-17 进度](./2026-12/README.md) 中沿用的 `D1…D12` 是迁移前的历史别名。

## 目录

| 月份 | 进度索引 |
| --- | --- |
| [2026-12](./2026-12/README.md) | 架构加深进度（由 `docs:index` 生成） |

## 相关

- 技能真源：[architecture-deepening](../../../.agents/skills/architecture-deepening/SKILL.md)
- 报告索引：[docs/architecture/reviews/README.md](../reviews/README.md)
- 根因排查进度（独立目录）：[docs/root-cause-to-close/2026-12/README.md](../../root-cause-to-close/2026-12/README.md)
