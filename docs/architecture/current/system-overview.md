# 系统全景

Adlo 以 Rust + Tauri 2.x 承载桌面宿主，实现位于 [`adlo/`](../../../adlo/README.md)。功能边界见 [阶段边界](../../../.agents/rules/phase-boundary.md)；选型和运行模式见 [技术选型](tech-stack.md)。

## 分层与启动

| 层 | 职责与入口 |
| --- | --- |
| 核心 | 共享内核、类型、错误、SQLite 迁移、`tracing`；`StoragePaths` 解析数据路径，见 [存储](storage.md)与[工程约束](../../development/constraints.md) |
| 领域服务 | 工作区、树/大纲/检索、受控命令与审批、检查点补丁、剪贴板、凭据与系统监视；细边界见[工作区](workspace-and-retrieval.md)、[任务治理](task-governance.md) |
| 桌面壳和界面 | 受权限保护的窗口、React/Zustand 工作区、编辑器、终端、中心/面板浏览器、存储设置与系统面板；功能源码见 [分析索引](../../analysis/README.md) |
| 宿主与环境 | DSH/OpenCode 共用 `harness-version` 管理版本，`webapp-host` 托管进程，`download-source` 配置来源；[环境依赖](env-dependencies.md)中的 `adl-env` 管检测/安装、`adl-hosted` 管版本与原子切换 |

1. 壳层启动时在下一次打开 SQLite/日志句柄之前检查挂起迁移；失败保留旧指针与源数据，诊断由存储层持有。
2. 窗口经过显式 CSP、capability 与命令白名单启动；WebView 不取得原生文件、进程、SQL 或凭据权限。
3. 前端的 UI/Store → 类型化桥 → 域命令或 HTTP/WS。流式输出经订阅推送，结果再入 Store；文件事件与运行活动分别进入对应消费路径。
4. Tauri 与浏览器可共享 HTTP 与 WS 服务器契约；Mock 只证明可模拟路径，不证明双端实测一致。补丁先审后应用、原文件验证、检查点与回滚见[任务治理](task-governance.md)。

## 安全与诊断

最小权限、CSP/capability、凭据隔离沿用[工程约束](../../development/constraints.md#安全与权限)。浏览器迁移态（Rune 壳 + CEF OSR sidecar）与历史 WebView2 宿主边界见 [内置浏览器](builtin-browser.md)。审计、业务日志、性能遥测、快照和凭据不混放；业务日志落点见 [开发操作手册](../../development/guide.md#环境日志与本地状态)，调试/取证的只读入口见 [会话取证](../../agents/session-evidence.md)。
