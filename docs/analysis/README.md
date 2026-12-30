# Analysis

本目录回答“**代码在哪里**”：按任务查导航，按需要进入源码。当前设计与规则归 [架构](../architecture/current/README.md) 和 [开发](../development/README.md)；研究取证归档在 [取证中心](../architecture/reviews/browser/README.md)，不要把其中的快照当成当前契约。

| 查找维度 | 入口 | 适用问题 |
| --- | --- | --- |
| Adlo 代码地图 | [adlo/](./adlo/README.md) | 从产品能力到源码根、入口和编码惯例 |
| Rune 壳 | [adlo/rune-app/README.md](../../adlo/rune-app/README.md) · [patterns/rust.md](./adlo/patterns/rust.md) | 桌面/Web 同源界面、状态、i18n、主题与无头场景 |
| Rust 与数据 | [rust-references.md](./adlo/rust-references.md) · [workspace.md](./adlo/workspace.md) | crate/入口定位、SQLite/数据流、Git/工作区 |
| 终端 / 浏览器 / 导航 | [terminal-reference.md](./adlo/features/terminal-reference.md) · [browser-reference.md](./adlo/features/browser-reference.md) · [workspace-navigation-reference.md](./adlo/features/workspace-navigation-reference.md) | Rune 模块与后端 crate 的对应入口 |
| 编码与测试模式 | [patterns/](./adlo/patterns/README.md) | 分层、阻塞边界与测试策略；规范仍以规则为准 |
| 验证与复现 | [operations.md](./adlo/operations.md) | 测试入口、源码断言、风险和复现线索 |
| 历史 Frontend 地图 | [frontend.md](./adlo/frontend.md) | **历史**：React/Tauri 前端已删除，仅供追溯，不代表当前实现 |

## Code Graph

每个实现工作树中的 `adlo/.codegraph/` 是本地 SQLite 索引，随工作树维护、不入库。符号和调用链用 [`codegraph_explore`](../../.opencode/plugins/codegraph-explore/index.ts) 或 `codegraph` CLI，字面量用 grep；完整方式见 [CodeGraph 技能](../../.agents/skills/codegraph-knowledge-graph/SKILL.md)。本目录的路径以快照时实际源码为准，修改实现时仅同步受影响入口；删旧文件前先用调用链确认影响范围。
