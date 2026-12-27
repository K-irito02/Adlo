# Architecture

当前设计的唯一入口：[当前架构](./current/README.md)。常驻项目背景见 [CONTEXT](../../CONTEXT.md)，领域词汇见 [GLOSSARY](../../GLOSSARY.md)，可执行约束见 [工程约束](../development/constraints.md)。

## 当前架构

先看 [系统全景](./current/system-overview.md) 与 [技术选型](./current/tech-stack.md)。按域查 [存储](./current/storage.md)、[终端](./current/terminal.md)、[浏览器](./current/builtin-browser.md)、[工作区与检索](./current/workspace-and-retrieval.md)、[任务治理](./current/task-governance.md)、[剪贴板](./current/clipboard-history.md)、[环境依赖](./current/env-dependencies.md)、[运行活动](./current/run-activity.md)、[应用更新](./current/update.md)，以及 [国际化](./current/internationalization.md)·[主题](./current/theming.md)。当前架构索引同时列出每页的职责。

## 历史与取证

- [审查与取证中心](./reviews/README.md)：每轮的交付报告、执行计划与状态，以及结算审查归档。`reviews/` 仅按主题日期归档，不再按能力域复制轮次报告。
- [未结算架构加深](./deepening/README.md)：只有活动轮次和待执行审查保留在 `deepening/current/`；不得为历史轮次重新建立重复记录。已结算的文件保存在[深度审查索引](./reviews/deepening-progress.md)。

新旧页面按“当前设计/历史证据”分工：新规则写进当前规则与设计；历史报告仅修正导航或明确的文字排版，不把当时的判断重写为现在的事实。
