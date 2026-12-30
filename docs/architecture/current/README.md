# 当前架构

记录当前实现的设计边界与协作契约；实现现状以源码为准，约束以 [规则](../../../RULES.md) 为准。按问题找入口，不必顺读全部页面。

| 主题 | 文档 | 先看什么 |
| --- | --- | --- |
| 系统全景 | [system-overview.md](system-overview.md) | 技术栈、运行模式、安全与数据边界 |
| 技术选型 | [tech-stack.md](tech-stack.md) | 选型理由、替代方案与 Rune 无头 E2E |
| 存储 | [storage.md](storage.md) | 路径解析、启动迁移、磁盘落点与共享边界 |
| 终端 | [terminal.md](terminal.md) | 引擎、渲染、布局、生命周期与调试入口 |
| 浏览器 | [builtin-browser.md](builtin-browser.md) | Rune + CEF 桌面浏览器、Web iframe 降级与历史边界 |
| 工作区与检索 | [workspace-and-retrieval.md](workspace-and-retrieval.md) | 工作区边界、Git、树与检索契约 |
| 运行活动 | [run-activity.md](run-activity.md) | 事件、回放与持久化上限 |
| 环境依赖 | [env-dependencies.md](env-dependencies.md) | 来源模型、安装、PATH 与诊断 |
| 剪贴板 | [clipboard-history.md](clipboard-history.md) | 捕获、保留上限、查看器与测试 |
| 应用更新 | [update.md](update.md) | 检查、暂存、安装与故障排查 |
| 任务治理 | [task-governance.md](task-governance.md) | 任务、批准、审计与恢复 |
| 国际化与主题 | [internationalization.md](internationalization.md) · [theming.md](theming.md) | 语言/主题归属、运行时契约 |

## 与相邻目录的分工

- **决策**：[架构决策记录](../../adr/README.md)；**术语**：[GLOSSARY.md](../../../GLOSSARY.md)；**界面规范**：[设计系统](../../design-system/README.md)。
- **怎么改**：[工程约束](../../development/constraints.md) · [开发手册](../../development/README.md)；[新增 IPC 域](../../development/adding-an-ipc-domain.md) 是接线清单。
- **现在在哪**：[源码索引](../../analysis/README.md)（含 [Rune 壳入口](../../../adlo/rune-app/README.md) 与 Rust crate 地图）；**历史证据**：[审查中心](../reviews/README.md)（全部按轮次或主题归档）。设计变化时更新本区；不要重写历史报告。
