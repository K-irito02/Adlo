# 测试模式线索

命令、最低通过条件和门禁真源是 [测试规则](../../../../.agents/rules/mandatory-testing.md)、[质量门禁](../../../../.agents/rules/quality-gates.md)与 [操作手册](../../../development/guide.md)。本页只帮助选测试层，不维护通过计数。

| 层 | 已有入口 | 主要断言边界 |
| --- | --- | --- |
| React/Store 行为 | `frontend/src/app/**/__tests__/`、组件同位测试、[shared IPC](../../../../adlo/frontend/src/shared/ipc)契约 | 真实的用户动作、状态变化、失败与取消；可在桥接接缝注入受控坏响应，优先用 behavior 不用实现细节锁死 |
| 浏览器预览 | `preview-bridge/`/`httpBridge` 和本地预览服务测试 | 在真实 HTTP/WS 与浏览器约束下验证，可同时检测只改 Tauri 导致的分叉 |
| Rust 单测/集成 | crate 内联测试、`crates/*/tests/`，共享 helper 按 crate 放置 | 纯状态/解析、真实事务、并发/取消/错误与协议；流程用 test-owned 数据，不碰用户数据根 |
| 跨端形状 | `shared/ipc` 形状、JSON 夹具与 Rust 序列化 | 两侧保留同一结构；夹具按真实类型生成，不删字段掩盖断链 |
| 真 Tauri 窗口 | `adlo/e2e/` 和 [WDIO 技能](../../../../.agents/skills/desktop-e2e-wdio/SKILL.md) | 原生窗口、真实 IPC、权限等桌面专属；opt-in，不替代人工双端验收 |

**选择优先**: 先找造成错误的边界和回归路径；数据/状态纯函数不够就上真实 handler，浏览器生效则连接真实服务端，WebView 原生行为则选真窗口。对于异步/取消，验证旧响应拒绝写入、失效资源可以回收；对契约，增加同一个字段不只改镜像。个别测试会用 `mock-bridge` 整体替代接口，不据此断言其他代码禁止逐方法注入或受控单测。无业务影响的测试数量不写在源码导航里。
