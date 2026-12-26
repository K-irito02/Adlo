# 架构文档

> **定位**：设计决策（记录"应该是什么"）。实现现状以源码为准，实现快照见 `../analysis/adlo/`。

本目录包含 Adlo项目的架构设计文档。

## 文档索引

### core/ — 核心架构

| 文档 | 内容 |
|------|------|
| [system-overview.md](./core/system-overview.md) | 系统整体架构概览（桌面宿主 + dsh harness 集成） |
| [tech-stack-alignment.md](./core/tech-stack-alignment.md) | 技术栈对齐方案 |
| [storage-locations.md](./core/storage-locations.md) | 存储路径解析与存储设置组实现参考（locator / Plan B 迁移 / Plan C 分组） |

### features/ — 功能实现

| 文档 | 内容 |
|------|------|
| [builtin-browser.md](./features/builtin-browser.md) | 内置浏览器实现方案 |
| [workspace-and-retrieval.md](./features/workspace-and-retrieval.md) | 工作区与检索架构 |
| [run-activity-and-run-summary.md](./features/run-activity-and-run-summary.md) | 运行活动与运行摘要 |
| [storage-settings.md](./features/storage-settings.md) | 存储设置与数据迁移 |

### cross-cutting/ — 横向治理

| 文档 | 内容 |
|------|------|
| [task-governance.md](./cross-cutting/task-governance.md) | 任务治理架构 |
| [theming.md](./cross-cutting/theming.md) | 主题系统架构 |
| [internationalization.md](./cross-cutting/internationalization.md) | 国际化架构设计 |

### reviews/ — 审查报告

| 文档 | 内容 |
|------|------|
| [reviews/README.md](./reviews/README.md) | 加深深度审查的轮次索引；候选按能力域回链到具体轮次 |
| [reviews/2026-12-26-deepening/](./reviews/2026-12-26-deepening/README.md) | 2026-12-26 轮次：3 个加深候选（B-22 / B-23 / B-39）的报告、状态表与执行计划 |
| [reviews/2026-12-26-deepening-b/](./reviews/2026-12-26-deepening-b/README.md) | 2026-12-26 晚轮次：3 个加深候选（B-29 / B-31 / B-43）的报告、状态表与执行计划 |
| [deepening/BACKLOG.md](./deepening/BACKLOG.md) | 加深机会台账：域覆盖表 + `B-<n>` 候选（状态 / 锚点 / 强度），轮次候选的唯一来源 |
| [deepening/README.md](./deepening/README.md) | `architecture-deepening` 独立进度索引与审查报告归档（独立于 `docs/root-cause-to-close/`） |
| [architecture-deepening](../../.agents/skills/architecture-deepening/SKILL.md) | 加深机会发现、HTML 审查报告规范、双轴审查循环与收尾（报告 / 循环要求已并入该技能） |

## 相关文档

- [设计系统](../design-system/) — UI 设计系统规范
- [开发规范](../development/) — 工程约束与治理规则
- [知识沉淀](../knowledge-base/) — 实施过程中的经验教训
- [adlo/AGENTS.md](../../adlo/AGENTS.md) — 实现工作区治理（技术栈、边界与约束；功能清单见 [core/system-overview.md](./core/system-overview.md)）
- [phase-boundary.md](../../.agents/rules/phase-boundary.md) — 项目形态与范围边界