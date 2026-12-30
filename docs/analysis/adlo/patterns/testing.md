# 测试模式线索

命令、最低通过条件和门禁真源是 [测试规则](../../../../.agents/rules/mandatory-testing.md)、[质量门禁](../../../../.agents/rules/quality-gates.md)与 [操作手册](../../../development/guide.md)。本页只帮助选测试层，不维护通过计数。

| 层 | 已有入口 | 主要断言边界 |
| --- | --- | --- |
| Rune 状态/渲染 | `cargo test -p adlo-rune --lib`（`lib.rs` 内联测试）与 `adlo-rune --scene <scene> --tree <json>` | 状态迁移、i18n、主题、面板/无障碍树关键节点；动态数据不翻译 |
| 脚本/工具链 | `pnpm --dir adlo run test:scripts`（`adlo/scripts/*.test.mjs`）与 `test:plugin-sdk` / `test:builtin-plugins` | 门禁脚本、打包/签名、工作树工具与插件契约；用临时目录隔离 |
| Rust 单测/集成 | crate 内联测试、`crates/*/tests/`，共享 helper 按 crate 放置 | 纯状态/解析、真实事务、并发/取消/错误与协议；流程用 test-owned 数据，不碰用户数据根 |
| 跨端形状 | 服务端 `serde` 类型、`rune-app/src/model.rs` 解析与 JSON 夹具 | 两侧保留同一结构；夹具按真实类型生成，不删字段掩盖断链 |
| 桌面无头 E2E | `pnpm --dir adlo run e2e:rune`（7 个无头场景 + `--tree` 非空断言） | 桌面壳启动/场景渲染回归；不替代真实窗口的人工视觉验收 |

**选择优先**: 先找造成错误的边界和回归路径；数据/状态纯函数不够就上真实 handler，Web 端降级路径连接真实服务端，桌面专属行为用无头场景 + 用户手动验收。对于异步/取消，验证旧响应拒绝写入、失效资源可以回收；对契约，增加同一个字段不只改镜像。无业务影响的测试数量不写在源码导航里。
