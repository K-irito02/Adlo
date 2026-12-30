# 系统全景

Adlo 以 Rust + Rune 承载桌面/Web 同源宿主，实现位于 [`adlo/`](../../../adlo/README.md)。功能边界见 [阶段边界](../../../.agents/rules/phase-boundary.md)；选型和运行模式见 [技术选型](tech-stack.md)。

## 分层与启动

| 层 | 职责与入口 |
| --- | --- |
| 核心 | 共享内核、类型、错误、SQLite 迁移、`tracing`；`StoragePaths` 解析数据路径，见 [存储](storage.md)与[工程约束](../../development/constraints.md) |
| 领域服务 | 工作区、树/大纲/检索、受控命令与审批、检查点补丁、剪贴板、凭据与系统监视；细边界见[工作区](workspace-and-retrieval.md)、[任务治理](task-governance.md) |
| Rune 壳 | 桌面与 wasm32 共用 `adlo/rune-app/src/`：窗口/面板、工作区、编辑器、终端、中心/面板浏览器、设置与环境、存储、系统面板；模块入口见 [Rune 壳 README](../../../adlo/rune-app/README.md) |
| 浏览器引擎 | 桌面经 CEF 158.1.0 OSR sidecar（`adlo/browser-engine`）本地 socket 渲染网页；Web 端保留 iframe 受限降级 |
| 宿主与环境 | DSH/OpenCode 共用 `harness-version` 管理版本，`webapp-host` 托管进程，`download-source` 配置来源；[环境依赖](env-dependencies.md)中的 `adl-env` 管检测/安装、`adl-hosted` 管版本与原子切换 |

1. `adl-server` 启动时在下一次打开 SQLite/日志句柄之前检查挂起迁移；失败保留旧指针与源数据，诊断由存储层持有。
2. Rune 壳经 `ADL_SERVER_URL` / `ADL_SERVER_PORT` 连接本机 `adl-server`，业务请求走 `rune-app/src/transport.rs`；客户端不取得原生文件、进程、SQL 或凭据权限。
3. 桌面专属能力（CEF 浏览器、PDF 光栅化辅助进程、系统媒体会话、默认浏览器接管）由 Rune 原生侧承载；Web 端按能力降级或明确提示不可用。
4. 补丁先审后应用、原文件验证、检查点与回滚见[任务治理](task-governance.md)；桌面无头场景由 `pnpm --dir adlo run e2e:rune` 回归。

## 安全与诊断

最小权限、凭据隔离与本地回环边界沿用[工程约束](../../development/constraints.md#安全与权限)与 [SECURITY.md](../../../SECURITY.md)。浏览器边界（Rune 壳 + CEF OSR sidecar、历史 WebView2 记录）见 [内置浏览器](builtin-browser.md)。审计、业务日志、性能遥测、快照和凭据不混放；业务日志落点见 [开发操作手册](../../development/guide.md#环境日志与本地状态)，调试/取证的只读入口见 [会话取证](../../agents/session-evidence.md)。
