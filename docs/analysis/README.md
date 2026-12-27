# Analysis

本目录回答“**代码在哪里**”：按任务查导航，按需要进入源码。当前设计与规则归 [架构](../architecture/current/README.md) 和 [开发](../development/README.md)；研究取证归档在 [取证中心](../architecture/reviews/browser/README.md)，不要把其中的快照当成当前契约。

| 查找维度 | 入口 | 适用问题 |
| --- | --- | --- |
| Adlo 代码地图 | [adlo/](./adlo/README.md) | 从产品能力到源码根、入口和编码惯例 |
| Frontend | [frontend.md](./adlo/frontend.md) | 功能目录、状态、桥接、i18n、布局与组件 |
| Rust 与数据 | [rust-references.md](./adlo/rust-references.md) · [workspace.md](./adlo/workspace.md) | crate/入口定位、SQLite/数据流、Git/工作区 |
| 编码与测试模式 | [patterns/](./adlo/patterns/README.md) | 选择器、动画、依赖注入与测试策略；规范仍以规则为准 |
| 验证与复现 | [operations.md](./adlo/operations.md) | 测试入口、源码断言、风险和复现线索 |
| 外部研究取证 | [WebView2 调研](../architecture/reviews/browser/README.md) | WebView2 能力、会话、身份与登录研究的原样本 |

## Code Graph

每个实现工作树中的 `adlo/.codegraph/` 是本地 SQLite 索引，随工作树维护、不入库。符号和调用链用 [`codegraph_explore`](../../.opencode/plugins/codegraph-explore/index.ts) 或 `codegraph` CLI，字面量用 grep；完整方式见 [CodeGraph 技能](../../.agents/skills/codegraph-knowledge-graph/SKILL.md)。本目录的路径以快照时实际源码为准，修改实现时仅同步受影响入口；删旧文件前先用调用链确认影响范围。
