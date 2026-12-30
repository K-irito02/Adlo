# 技术选型

当前基线由 [实现工作区说明](../../../adlo/AGENTS.md) 与仓库清单持有。本页只记选择理由和适用边界，不复制版本号。

| 选择 | 理由与约束 | 适用边界 |
| --- | --- | --- |
| Rust + Rune（桌面/wasm32 同源） | 一套 Rust 源码渲染原生桌面与 Web 界面，业务能力经 `adl-server` HTTP/WS 复用；不再维护 Tauri + React 双栈 | 桌面专属能力需有 Web 降级路径；Web 端不假定原生辅助进程存在 |
| Rust 类型 + `serde` | 错误和契约显式；服务端与 Rune 客户端共享 Rust 类型，JSON 线形状由测试锁定 | 跨进程契约变更需同步服务端与 Rune 客户端 |
| `tokio` + `reqwest` | 异步网络与调度；阻塞 I/O 应 `spawn_blocking`，后台负载有界 | 路由、渠道与权限由领域层负责，不能仅靠异步运行时阻止阻塞 |
| `rusqlite` + 版本化迁移 | 本地数据库事务、可控依赖和存储路径；无须给每张表引入异步映射 | 参数绑定、恢复与迁移仍需实现，客户端永远不持任意 SQL |
| libghostty-vt（`crates/ghostty-vt` / `crates/pty`） | 终端解析与 PTY 生命周期在 Rust 后端，二进制渲染帧经 `/pty` WS 下发，Rune 侧解码绘制 | 终端渲染帧与后端能力契约需双端一致；Web 端依赖 `adl-server` 可达 |
| CEF 158.1.0 OSR sidecar | 桌面网页离屏渲染为 BGRA `cpu_frame` 交给 Rune 场景合成；自建索引/校验/打包链 | 仅桌面；Web 端 iframe 受限降级；许可与引擎升级按 ADR 0072/0073 |
| `tracing`、`notify` | 结构化日志与事件驱动文件变化，不以轮询模拟推送 | 推送后仍需策略校验与处置 |
| `keyring` + 加密文件降级 | 优先 OS 凭据库；在无可用 keyring 环境提供受控替代 | 回退文件不是默认共享凭据库，权限和清理范围见[约束](../../development/constraints.md) |
| `adlo-rune` 无头场景 + `e2e:rune` | 用 `--scene <scene> --tree` 校验渲染树非空，覆盖桌面/Web 共用壳的核心界面回归 | 不进入 `check:all`，不替代真实窗口的人工视觉验收 |

环境获取与桌面启动见 [环境依赖](env-dependencies.md)；依赖升级和门禁见 [开发手册](../../development/README.md)。这些选择可在具体场景被替代，必须保留行为契约与证据。
