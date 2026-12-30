# Rust 模式线索

目录和入口见 [Rust 源码定位](../rust-references.md)。规范以 [Rust 规则](../../../../.agents/rules/rust-patterns.md)及[工程约束](../../../development/constraints.md)为准。

- **从调用关系理解边界**：内核/类型/错误常被多个上层引用，但并非每个库单向依赖、每项能力都有 trait。单实现 trait、无必要抽象不是默认模式；新共享接口要覆盖真实所有权或跨端需求。以 [内核](../../../../adlo/crates/kernel/src/lib.rs)引用和调用链核实，不画一棵未经证实的总依赖树。
- **进程边界先做主**：PTY 用按会话独占引擎线程和有界队列，WS 有界输出反压 PTY 读取；后台阻塞任务用 `spawn_blocking`。不把整个应用做成一个 async 线程，见 `crates/server/src/terminal_engine.rs` 与 `crates/pty/src/coalesce.rs`（设计见 [终端](../../../architecture/current/terminal.md)）。
- **命令与错误**：`Result<T, AppError>` 携带可转换的错误，Rune 客户端 `transport.rs` 再映射为界面结果；不是所有错误在同一层转文案。底层通常不读懂 UI，服务端也不等同于 Rune 壳。
- **文件与数据**：路径规范化、symlink 逃逸守卫、SQLite 参数绑定与受控写入各自在拥有者；自建命令不提供任意 SQL 或任意目标。备份/回滚/前置检查与数据库 schema 迁移不是同一种事务。见 [存储](../../../architecture/current/storage.md)与[任务治理](../../../architecture/current/task-governance.md)。
- **外部流量可观测但有限**：tracing/审计保留诊断上下文，但不采全文凭据、未过滤用户文本或会话内容；凭据独立于普通日志。来源与信任边界见 [环境依赖](../../../architecture/current/env-dependencies.md)。

局部“克隆数据再并入”、`unwrap_or` 兜底、多个 spawn 任务并非应推广的普遍姿势；用调用路径与失败行为判断，不把模式线索当测试或安全证据。
