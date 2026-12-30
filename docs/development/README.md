# Development

当前规则、操作步骤和源码定位分开维护：

| 想知道 | 入口 | 内容 |
| --- | --- | --- |
| 改动必须遵守什么 | [工程约束](constraints.md) | 双端与分层、安全、i18n、主题、持久化；与 [规则表](../../RULES.md)冲突时规则表为准 |
| 命令怎么跑、环境怎么配 | [开发操作手册](guide.md) | 启动、运行、日志、本地资料与升级 |
| 新功能如何接线 | [新增 IPC 域](adding-an-ipc-domain.md) | Rust 端点、Rune transport/State、UI、文案和测试 |
| 查日志和现场状态 | [日志与取证](logs.md) · [会话取证](../agents/session-evidence.md) | 原生日志取证与运行实例/调试入口 |
| 技能、预算与工作树 | [技能维护](skills.md) · [本地工作树](local-worktrees.md) | 本机同步与技能发布机制；跨树开发步骤见[技能](../../.agents/skills/parallel-branch-development/SKILL.md) |
| 查代码或历史依据 | [源码索引](../analysis/README.md) · [审查中心](../architecture/reviews/README.md) | 当前落点与可追溯证据 |
