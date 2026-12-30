# Adlo - 实现工作区规则

本目录是 `Adlo` 的真实实现工作区，基于 **Rust + Rune**。

> 本文件中的 `pnpm` / `cargo` 命令默认在 `adlo/` 下执行；需要从仓库根执行时写明 `pnpm --dir adlo ...`。

## 技术栈

| 层级      | 技术                                                                                                                                                                                                                             |
| --------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 后端      | Rust stable + tokio + rusqlite + serde + tracing；`adl-server` 经本地 HTTP/WS 提供能力 |
| 界面      | Rune（`rune-app/`，Rust 原生桌面/Web 同源）；终端由 libghostty-vt 引擎（Rust）驱动，Rune 侧自建帧解码与渲染 |
| 桥接      | `adl-server` HTTP/WS + `rune-app/src/transport.rs` 等 Rune 客户端 |
| 打包      | Rune 独立打包链（`pnpm run rune:package[:release]`、`rune:nsis`、`rune:release`） |
| 包管理    | pnpm（脚本）/ Cargo（Rust） |
| 质量      | `cargo clippy` + `cargo fmt` + `check:fast` + `check:repo` + `test:scripts` |
| 门禁      | 唯一真源：[`.agents/rules/quality-gates.md`](../.agents/rules/quality-gates.md)。日常 `pnpm --dir adlo run check:fast`；合并/发布前 `pnpm run check:all`（含仓库卫生 `check:repo`）。全量必须先获用户批准；按 `parallel-branch-development` 技能合并/对齐分支时，其规定的 `check:all` 视为随合并请求预先批准 |
| 凭据存储  | `crates/credential/`（keyring + 加密文件降级）                                                                                                                                                                                   |

应用存储（Locator / 启动期迁移 Plan B / 设置组 Plan C）的实现参考见 [docs/architecture/core/storage-locations.md](../docs/architecture/current/storage.md)；统一根、日志目录与 `ADL_STORAGE_LOCATOR_PATH` 落点也以该文为准。

## 项目形态

当前形态：**桌面应用宿主**（Rust + Rune 桌面/Web 同源壳 + `adl-server` 后端）。

- 能力清单与实现落点：[system-overview.md](../docs/architecture/current/system-overview.md#分层与启动)（AGENTS 不复制清单，只保留边界与约束）。
- 终端子系统文件地图与 PTY 生命周期：[terminal.md](../docs/architecture/current/terminal.md)。
- 应用更新子系统文件地图：[update.md](../docs/architecture/current/update.md)。
- 架构概念与文件落点：[CONTEXT.md](../CONTEXT.md)；并行 / 运行：技能 [parallel-branch-development](../.agents/skills/parallel-branch-development/SKILL.md)（唯一真源）；调试见 [调试工具](#调试工具) 与根 [root-cause-to-close](../.agents/skills/root-cause-to-close/SKILL.md)。
- 测试计数不在此维护，运行 `pnpm run cargo:test` / `cargo test -p adlo-rune --lib` 获取。

## 安全边界

| 层           | 允许                             | 禁止                             |
| ------------ | -------------------------------- | -------------------------------- |
| Rust Backend | 文件系统、SQLite、模型请求、凭据 | 直接操作 DOM                     |
| Rune 客户端  | UI 渲染、状态编排、订阅事件      | 直接访问系统能力、密钥、原始 SQL |

跨进程能力通过 `adl-server` HTTP/WS 端点与 Rune 客户端隔离；敏感能力仅经后端执行。

## 双端一致性

所有功能必须双端可用；规范见 [根目录 AGENTS.md](../AGENTS.md#双端一致性)。

## 命令规范

- 新 HTTP/WS 端点必须类型化（`serde`），并同步 Rune 客户端
- 返回 `Result<T, AppError>` 结构化错误
- SQLite schema 变更必须附带迁移脚本

### 桌面 E2E（按需）

```powershell
pnpm run e2e:rune   # 构建 adlo-rune 后跑 shell/ready/wizard/workspace/terminal/browser/error 无头场景
```

- 逐一运行 `adlo-rune.exe --scene <scene> --tree <json>` 并校验渲染树非空；`-- --skip-build` 或 `ADLO_RUNE_BIN` 复用已构建二进制。
- 套件不进 `check:all`；场景说明与无头参数见 [rune-app/README.md](./rune-app/README.md)，排查指南见技能 `desktop-e2e-wdio`。

## 设计系统约束

| 约束    | 规则                                                                                            |
| ------- | ----------------------------------------------------------------------------------------------- |
| 颜色    | 必须使用 CSS 自定义属性 `var(--…)`                                                              |
| 图标    | SVG 格式，继承 `currentColor`（不用 emoji）；动画反馈可用 `lucide-animated`（MIT 许可） |
| Tooltip | 自定义 Tooltip 组件与原生 `title` 均可使用，具体方案开发时由用户决策（见 [.agents/rules/design-system.md](../.agents/rules/design-system.md) 与 ui-patterns.md §9）                |
| 窗口    | 最小宽度 640px                                                                                  |

CSS 选择器/层叠/布局/主题变更：按 [desktop-ui-verification.md](../.agents/rules/desktop-ui-verification.md) 用 `ui-probe.mjs` 读取计算样式（亮暗两套）；主观 UI/UX 验收仍由用户完成。详见 [docs/design-system/](../docs/design-system/)。

## 状态架构（Rune）

- 真源：`rune-app/src/lib.rs` 的 `State` 与各域状态模块（`shell.rs`、`workspace.rs`、`editor.rs`、`terminal.rs`、`terminal_ui.rs`、`browser.rs`、`harness_ui.rs`、`periph.rs`、`patch_ui.rs` 等）；字段清单以模块实测为准，本文件不复制。
- 跨进程能力经 `rune-app/src/transport.rs` 的 HTTP/WS 客户端访问 `adl-server`；会话文件与偏好落在服务端返回的数据根，不存在独立前端 Store / localStorage 持久化层。

## 调试工具

日志收起器 / 导出 API / CDP 驱动 / 日志检索 / 持久化状态 / 渲染取证的完整命令表在
[commands.md 的「调试与取证入口」](../.agents/rules/commands.md#调试与取证入口)（单源，`adlo/` 下执行）。

**优先级**：调试日志收起器是最高优先级的调试手段，遇到 UI/交互问题时优先使用。详见 [仓库根 AGENTS.md](../AGENTS.md#问题排查与调试)。

**vendored 第三方源码**（整体拷贝 + 打补丁的 crate，如 `crates/fxtranslate`）：在 [scripts/vendored-crates.mjs](./scripts/vendored-crates.mjs) 登记目录并写 `VENDORED.md`（成员另登包名）；否则 `cargo clippy --all-targets` 会因上游自带 tests 编译失败。

日志 CLI 与三个进程落点的完整说明见 [docs/development/log-system-manual.md](../docs/development/logs.md)；本表只列入口。

## 问题排查规范

先定位根因；用调试手段代替猜测。调试手段与优先级见 [根目录 AGENTS.md](../AGENTS.md#问题排查与调试) 与 [dev-rules.md](../.agents/rules/dev-rules.md#问题排查规范)。

## 未发布阶段约束

未发布阶段只保留当前数据格式；不保留旧版解析 / 版本迁移层或向后兼容重导出（发布后需先与用户确认）。完整约束见 [project-engineering-constraints.md](../docs/development/constraints.md)。

## 文档入口

- [README.md](./README.md) / [CONTRIBUTING.md](./CONTRIBUTING.md)
- [system-overview.md](../docs/architecture/current/system-overview.md) · [docs/design-system/](../docs/design-system/) · [docs/operations/ui-manual/](../docs/operations/ui-manual/)（`check:repo` 校验选择器仍存在）
- [storage-locations.md](../docs/architecture/current/storage.md) · [docs/analysis/adlo/](../docs/analysis/adlo/)（ADL 源码地图）
- [workspace-management.md](../docs/analysis/adlo/workspace.md) 的「右侧面板导航树结构（文件 / 变更）」与「右侧面板编辑器与差异编辑器」分层表 — 改 `FileNavigatorShell` / 文件树 / 变更树或 `CodeEditor` / `DiffViewer` 前先读，不要从 1000+ 行文件逐个 grep
- 并行分支开发：[parallel-branch-development](../.agents/skills/parallel-branch-development/SKILL.md)（唯一真源）

## 磁盘空间管理

- 第三方依赖 `debug=1` + `opt-level=1`；自有 crate 白名单保留 `debug=2`（`.cargo/config.toml`）。
- **dev 实例状态不在 `target/`**：`pnpm run dev` / `dev:web` / `dev:both`（`run-rune-surface.mjs`）每次在系统临时目录创建隔离 `adl-server` 数据根、端口与日志目录（`--keep-logs` 保留、`--log-dir` 覆盖），按工作树派生 `ADL_INSTANCE_ID` 并随进程清理；安装版数据根在 `%APPDATA%\<identifier>`（默认 `com.adlo.app`），包含应用库、浏览器 profile、`env-hosted/` 与日志。两处都不受 `cargo clean` 影响；逐路径对照表见 [storage-locations.md](../docs/architecture/current/storage.md#同机实例的路径)。
- **清理策略**：`target/debug` 超过 30 GB → `pwsh -NoProfile -File .cargo\clean-target.ps1`（保留 dev 状态；`-WhatIf` 干跑）。脚本先做进程预检，`adlo-rune.exe` / `adl-server.exe` 被占用时退出码 2；确需连 dev 状态一起删，显式加 `-IncludeInstanceState`。
- **跨工作树**：`pnpm run worktree:disk` 报告各槽体积、`cleaned`（距上次清理）与 `session`（active 会话占用；报告默认只扫描 `target/`，`node_modules` / `.adl-instance` 仅在 `--include-node-modules` / `--include-instance-state` 时测量，未测量显示 `—`）；`-- --only <branch,…> --clean` 只清理点名的工作树（默认只删 `target/`，`--include-node-modules` / `--include-instance-state` 才连依赖与 dev 状态；locked dev image 或他人**非 stale** active claim 时跳过，stale claim 只打印 NOTE 并被忽略；`--dry-run` 不扫描大小只打印待删目录名；`--force` 仅在用户明确批准后使用），清理事件追加到 `adlo/.adl-instance/clean-events.jsonl`。其余开关见 `-- --help`。注册表维护用 `pnpm run worktree:sessions`：`--reap` 把 stale active（默认阈值 24h，与注册表 stale 一致）收口为 paused，并顺带 `--purge`（默认删除 30 天前的 done / merged / paused 条目，active 永不删除；`--purge-after 90d` 调整阈值，`--dry-run` 预览）。stale 他人 active claim 不再阻塞 `worktree:env`、`worktree:session claim/check` 与磁盘清理，但不擅自修改他人注册表文件。
- 所有删除均为**永久删除**：不进回收站/垃圾箱。

相关文件：`.cargo/config.toml`（alias `rebuild` = `clean && build`、`prune` = `clean`）。
