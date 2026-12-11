# Adlo - 实现工作区规则

本目录是 `Adlo` 的真实实现工作区，基于 **Rust + Tauri 2.x**。

> 本文件中的 `pnpm` / `cargo` 命令默认在 `adlo/` 下执行；需要从仓库根执行时写明 `pnpm --dir adlo ...`。

## 技术栈

| 层级      | 技术                                                                                                                                                                                                                             |
| --------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 后端      | Rust stable + Tauri 2.x + tokio + rusqlite + serde + tracing                                                                                                                                                                     |
| 前端      | React 19 + Vite + Zustand + TypeScript + CodeMirror 6 + xterm.js；Markdown 预览 markdown-it + starry-night（高亮）+ github-markdown-css                                                                                          |
| 桥接      | `#[tauri::command]` + `@tauri-apps/api`                                                                                                                                                                                          |
| 打包      | `cargo tauri build`                                                                                                                                                                                                              |
| 包管理    | pnpm（前端）/ Cargo（Rust）                                                                                                                                                                                                      |
| 质量      | `cargo clippy` + `cargo fmt` + ESLint v9（flat）+ Prettier + TypeScript-ESLint + React Hooks plugin                                                                                                                              |
| 门禁      | 唯一真源：[`.agents/rules/quality-gates.md`](../.agents/rules/quality-gates.md)。日常 `pnpm --dir frontend run check:changed`；合并/发布前 `pnpm run check:all`（含仓库卫生 `check:repo` 与前端 `check:full`）。全量必须先获用户批准 |
| 凭据存储  | `crates/credential/`（keyring + 加密文件降级）                                                                                                                                                                                   |

应用存储（Locator / 启动期迁移 Plan B / 设置组 Plan C）的实现参考见 [docs/architecture/core/storage-locations.md](../docs/architecture/core/storage-locations.md)；统一根、日志目录与 `ADL_STORAGE_LOCATOR_PATH` 落点也以该文为准。

## 项目形态

当前形态：**桌面应用宿主**（Rust + Tauri 2.x + React 19 WebView）。

- 能力清单与实现落点：[system-overview.md](../docs/architecture/core/system-overview.md#已实现能力清单详细)（AGENTS 不复制清单，只保留边界与约束）。
- 终端子系统文件地图与 PTY 生命周期：[terminal.md](../docs/architecture/features/terminal.md)。
- 应用更新子系统文件地图：[update.md](../docs/architecture/features/update.md)。
- 架构概念与文件落点：[CONTEXT.md](../CONTEXT.md)；并行 / 运行：技能 [parallel-branch-development](../.agents/skills/parallel-branch-development/SKILL.md)（唯一真源）；调试见 [调试工具](#调试工具) 与根 [root-cause-to-close](../.agents/skills/root-cause-to-close/SKILL.md)。
- Tauri capability / internals 排查：[tauri-capability-window-webview-remote.md](../docs/knowledge-base/tauri-backend/tauri-capability-window-webview-remote.md)。
- 测试计数不在此维护，运行 `pnpm run cargo:test` / `pnpm --dir frontend run test` 获取。

## 安全边界

| 层           | 允许                             | 禁止                             |
| ------------ | -------------------------------- | -------------------------------- |
| Rust Backend | 文件系统、SQLite、模型请求、凭据 | 直接操作 DOM                     |
| WebView      | UI 渲染、状态编排、订阅事件      | 直接访问系统能力、密钥、原始 SQL |

跨进程能力通过 `#[tauri::command]` + `capabilities/*.json` 白名单暴露。

## 双端一致性

所有功能必须双端可用；规范见 [根目录 AGENTS.md](../AGENTS.md#双端一致性)。

## 命令规范

- 新 Tauri Command 必须类型化（`serde`）、登记到 `capabilities/*.json`
- 返回 `Result<T, AppError>` 结构化错误
- SQLite schema 变更必须附带迁移脚本

### 桌面 E2E（按需）

```powershell
pnpm run e2e:build   # 内置 stage:sidecar；用 debug + --features e2e（不是 release）
pnpm run e2e         # 必须经 e2e/run-e2e.mjs 包装器
```

- 包装器清理 Windows 硬杀留下的 `adl-server.exe` 孤儿；结果摘要写入 `e2e/artifacts/last-run.json`；数据目录隔离在 `%APPDATA%\com.adlo.app.e2e`。
- 套件不进 `check:all`；用例规则、排障与从零重建见技能 `desktop-e2e-wdio`。

## 设计系统约束

| 约束    | 规则                                                                                            |
| ------- | ----------------------------------------------------------------------------------------------- |
| 颜色    | 必须使用 CSS 自定义属性 `var(--…)`                                                              |
| 图标    | SVG 格式，继承 `currentColor`（不用 emoji）；动画反馈可用 `lucide-animated`（MIT 许可） |
| Tooltip | 自定义 Tooltip 组件与原生 `title` 均可使用，具体方案开发时由用户决策（见 [.agents/rules/design-system.md](../.agents/rules/design-system.md) 与 ui-patterns.md §9）                |
| 窗口    | 最小宽度 640px                                                                                  |

CSS 选择器/层叠/布局/主题变更：按 [desktop-ui-verification.md](../.agents/rules/desktop-ui-verification.md) 用 `ui-probe.mjs` 读取计算样式（亮暗两套）；主观 UI/UX 验收仍由用户完成。详见 [docs/design-system/](../docs/design-system/)。

## Stores 架构（Zustand 切片合并模式）

- 真源：`frontend/src/app/stores/slicedStore.ts`（切片合并 Store）；完整类型接口 `StoreState.ts`；性能选择器 `selectors.ts`（`useShallow`）。
- 切片（`slices/`）与跨切片 action 模块（`actions/`）的数量与清单以 `slicedStore.ts` 实测为准，本文件不复制；localStorage 持久化走 `persisted/registry.ts` 中心登记表。

## 调试工具

> 以下命令在 `adlo/` 下执行。

| 功能       | 说明                                                                                             |
| ---------- | ------------------------------------------------------------------------------------------------ |
| 日志收起器 | `frontend/src/app/utils/debugLogCollector.ts`，拦截所有 console 输出，自动收起存储               |
| 导出 API   | 控制台 / Agent 读取 `window.__dlDebugLogs` / `window.__exportDebugLogs`（界面不提供复制按钮）    |
| 自动写入   | `.adl-logs/`（debug 构建）；Tauri 桌面壳 `debug-logs*.txt`、浏览器模式 `debug-logs-browser*.txt` |
| 后端命令   | `src-tauri/src/commands/app.rs` → `write_debug_logs_to_project`                                  |
| 日志检索   | `pnpm run log:tail -- --file <path> --grep <regex> [--tail 80] [--max-line-chars 800]`（UTF-8 安全；超长行默认保留头尾并截断，替代被禁的 `Select-String`；`--grep` 支持开头 `(?i)` 忽略大小写） |
| 持久化状态 | `node scripts/read-webview-state.mjs --identifier <id> --key <localStorage 键>`（只读解码 WebView2 localStorage；落点见 [storage-locations.md](../docs/architecture/core/storage-locations.md)） |
| 渲染取证   | `ADL_WEBVIEW_DEBUG_PORT=9333 pnpm dev:tauri` → CDP（`/json/list`、`Page.captureScreenshot`、`Runtime.evaluate`；外部 `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS` 会被覆盖）。正式版默认关；让用户复现时加 `ADL_WEBVIEW_DEBUG_ALLOW_RELEASE=1` 并设同端口后重启。终端专题见 [terminal.md](../docs/architecture/features/terminal.md#调试入口) |
| 驱动已运行窗口 | `node scripts/cdp-eval.mjs --port <cdp> --file <js>`（支持 async IIFE/await，可在同一文件里做完「改尺寸 → 等 → 读状态」；另有 `--expr` / `--hover` / `--drag-*`） | 复现或驱动已运行实例时用它，不要自建 CDP 客户端 |
| CDP 归属   | **连 CDP 前先跑 `pnpm run dev:status`**：它列出每个 CDP 端口的 `owner`（`(main)` / `slot-N`）与页面 URL。端口已按工作树派生（主工作树 9333，slot-N → 9333+N），但显式设过 `ADL_WEBVIEW_DEBUG_PORT` 时仍可能撞。探到别的工作树的窗口会表现为「插件清单为空」「标签页不存在」这类**假象**，不是业务 bug |
| 网络预检   | `pnpm run probe:net`（长操作前确认 Gitee/GitHub 的 API 与 git 端点可达） |
| 剪贴板 E2E | `pnpm run test:clipboard-e2e`（会写系统剪贴板，手工触发；断言 `clip.exe` ×N 全部入库） |
| 浏览器后端 | `frontend/dev/previewWorkspaceService/`（`logging.ts` → `writeDebugLogs`）                       |

**优先级**：调试日志收起器是最高优先级的调试手段，遇到 UI/交互问题时优先使用。详见 [仓库根 AGENTS.md](../AGENTS.md#问题排查与调试)。

**vendored 第三方源码**（整体拷贝 + 打补丁的 crate，如 `crates/fxtranslate`）：在 [scripts/vendored-crates.mjs](./scripts/vendored-crates.mjs) 登记目录并写 `VENDORED.md`（成员另登包名）；否则 `cargo clippy --all-targets` 会因上游自带 tests 编译失败。

日志 CLI 与三个进程落点的完整说明见 [docs/development/log-system-manual.md](../docs/development/log-system-manual.md)；本表只列入口。

## 问题排查规范

先定位根因；用调试手段代替猜测。调试手段与优先级见 [根目录 AGENTS.md](../AGENTS.md#问题排查与调试) 与 [dev-rules.md](../.agents/rules/dev-rules.md#问题排查规范)。

## 未发布阶段约束

未发布阶段只保留当前数据格式；不保留旧版解析 / 版本迁移层或向后兼容重导出（发布后需先与用户确认）。完整约束见 [project-engineering-constraints.md](../docs/development/project-engineering-constraints.md)。

## 文档入口

- [README.md](./README.md) / [CONTRIBUTING.md](./CONTRIBUTING.md)
- [system-overview.md](../docs/architecture/core/system-overview.md) · [docs/design-system/](../docs/design-system/) · [docs/operations/ui-manual/](../docs/operations/ui-manual/)（`check:repo` 校验选择器仍存在）
- [storage-locations.md](../docs/architecture/core/storage-locations.md) · [docs/analysis/adlo/](../docs/analysis/adlo/)（ADL 源码地图）
- 并行分支开发：[parallel-branch-development](../.agents/skills/parallel-branch-development/SKILL.md)（唯一真源）

## 磁盘空间管理

- 第三方依赖 `debug=1` + `opt-level=1`；自有 crate 白名单保留 `debug=2`（`.cargo/config.toml`）。
- **dev 实例状态不在 `target/`**：launcher 登记（`dev-instance.json`）、locator 指针与 adl-server 数据根在 `adlo/.adl-instance/`（gitignored）；**桌面壳数据根与 WebView2 profile 在 `%APPDATA%\<identifier>`**（`com.adlo.app` / `com.adlo.app.<worktree>`，含 `site-meta-cache.db`）。两处都不受 `cargo clean` 影响；旧工作树的 `target/adl-instance/` 会在首次清理时迁移过去。逐路径对照表见 [storage-locations.md](../docs/architecture/core/storage-locations.md#多工作树-dev-实例的磁盘落点排查用)。
- **清理策略**：`target/debug` 超过 30 GB → `pwsh -NoProfile -File .cargo\clean-target.ps1`（保留 dev 状态；`-WhatIf` 干跑）。脚本先做进程预检，`adlo.exe` / `adl-server.exe` 被占用时退出码 2；确需连 dev 状态一起删，显式加 `-IncludeInstanceState`。
- **跨工作树**：`pnpm run worktree:disk` 报告各槽体积、`cleaned`（距上次清理）与 `session`（active 会话占用）；`-- --only <branch,…> --clean` 只清理点名的工作树（默认只删 `target/`，`--include-node-modules` / `--include-instance-state` 才连依赖与 dev 状态；他人 active 会话占用或 dev 镜像被占用时跳过，`--force` 需用户批准），清理事件追加到 `adlo/.adl-instance/clean-events.jsonl`。其余开关见 `-- --help`。注册表维护用 `pnpm run worktree:sessions`：`--reap` 把 stale active 收口为 paused，并顺带 `--purge`（默认删除 30 天前的 done / merged / paused 条目，active 永不删除；`--purge-after 90d` 调整阈值，`--dry-run` 预览）。
- 所有删除均为**永久删除**：不进回收站/垃圾箱。

相关文件：`.cargo/config.toml`（alias `rebuild` = `clean && build`、`prune` = `clean`）。
