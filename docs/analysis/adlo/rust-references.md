# Rust 源码定位

源码根 `adlo/`。下表按职责指向包或 crate/模块入口，不是依赖图或精确成员表；成员名由 `adlo/Cargo.toml` 与各 `Cargo.toml` 给出。有名称或调用关系的问题先用 [CodeGraph](../../../.agents/skills/codegraph-knowledge-graph/SKILL.md)。

| 关注点 | 路径 | 主要责任 |
| --- | --- | --- |
| 核心路径与共享值 | `crates/kernel/src/` · `crates/types/src/` | `StoragePaths`、配置/事件、公共 DTO 与契约类型 |
| 错误与日志 | `crates/errors/src/lib.rs` · `crates/adl-logging/src/` | 统一 `AppError`、tracing、过滤、模式、会话保留 |
| 数据库 | `crates/storage/src/` · `crates/migration/src/` | 连接、CRUD、实体/会话存储、版本化迁移；见 [存储](../../architecture/current/storage.md) |
| 凭据与系统 | `crates/credential/src/` · `crates/ci-status/src/` · `crates/clipboard/src/` | keyring+加密降级、CI 状态查询、系统剪贴板历史与终端 OSC 52 读写 |
| 工作区与检索 | `crates/workspace/src/` | detect/open、Git、watch、树、搜索与预览；见 [工作区补充](./workspace.md) |
| 终端与进程 | `crates/pty/src/` · `crates/server/src/terminal_engine.rs` · `../crates/ghostty-vt/` | Shell、ConPTY、终端解析和帧；另见 [终端设计](../../architecture/current/terminal.md)与 [终端补充](./features/terminal-reference.md) |
| 变更引擎 | `crates/change-engine/src/` | Patch、Snapshot、Revert、validation 与语言识别；见 [变更源码](./workspace.md#编辑器与变更) |
| 服务端 | `crates/server/src/` | HTTP handler、路由、WebSocket、服务启动和测试状态；浏览器/环境/存储/Dsh 的服务实现 |
| 下载与宿主 | `crates/download-source/src/` · `crates/harness-version/src/` · `crates/adl-hosted/src/` · `crates/webapp-host/src/` | 源/代理、版本、来源/工具描述符、托管进程、原子换装与任务；见 [环境依赖](../../architecture/current/env-dependencies.md) |
| 系统监视 | `crates/sysmon/src/` | CPU/磁盘/网络/进程数据提供者 |

## 工作区与变更引擎

`workspace` 的 [入口](../../../adlo/crates/workspace/src/lib.rs) 关联检测、文件操作、Git、watch、树缓存、搜索和预览子模块；并发约束受文件锁与业务作用域控制。跨进程 Git 清理环境的辅助函数应复用，不能手拼仓库定位参数。

`change-engine` 的 [入口](../../../adlo/crates/change-engine/src/lib.rs) 和 [文档差异](../../../adlo/crates/change-engine/src/document_patch.rs) 提供服务边界；`patch_create` 生成变更、`patch_apply` 正反向应用、`snapshot`/`revert` 维护检查点、`validation` 收集验证结果。`similar` 是 diff 能力，SQLite 等持久化由其他 crate 提供，不将该 crate 误认成数据库事务或整个审批器。详见 [补丁源码入口](./workspace.md#编辑器与变更)。

## 系统与基础设施

基础侧 [内核](../../../adlo/crates/kernel/src/lib.rs) 持路径与共享配置，[错误](../../../adlo/crates/errors/src/lib.rs)、[日志](../../../adlo/crates/adl-logging/src/lib.rs)、[存储](../../../adlo/crates/storage/src/lib.rs)、[迁移](../../../adlo/crates/migration/src/lib.rs) 定义基础设施。面向用户的系统域（剪贴板、CI、监视）有各自包根；凭据落盘用 `credential`，不能复用普通日志或配置通道。新增共同依赖时先看现有包根和 [工程约束](../../development/constraints.md)。
