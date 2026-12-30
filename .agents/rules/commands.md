---
description: 常用命令与环境设置速查（Rune 开发、门禁、打包发布、审查与工作树工具）
globs: adlo/**
alwaysApply: false
---

# 常用命令速查

> 命令默认在 `adlo/` 执行（`rune-app/`、`scripts/` 相对 `adlo/`）。在仓库根执行时用 `pnpm --dir adlo run <script>`，或用根包装 `pnpm run adlo -- <adlo-script>`（自动切到 `adlo/`）。**目录基准防错**：在 `adlo/` 内不要再写 `pnpm --dir adlo` / `node adlo/scripts/...`；在仓库根不要写 `pnpm --dir frontend`（旧前端目录已删除）。

## 开发与运行

| 命令 | 用途 |
|------|------|
| `pnpm run dev` / `pnpm run dev:rune` | Rune 桌面开发：`scripts/run-rune-surface.mjs --mode desktop` 构建 `adl-server` / `adlo-rune`，在系统临时目录创建隔离数据根、locator 与日志目录，启动 `adl-server --port 0` 后运行 `adlo-rune`；打印 `[rune-dev] server=…`，退出清理子进程与临时数据根 |
| `pnpm run dev:web` | Rune 浏览器预览：构建 wasm32（`cargo build -p adlo-rune --lib --target wasm32-unknown-unknown` + 匹配 `Cargo.lock` 版本的 `wasm-bindgen`），启动隔离 `adl-server` 与 loopback 静态预览服务器；打印 `[rune-dev] server=…` / `[rune-dev] web=http://127.0.0.1:<port>/`，需 `wasm32-unknown-unknown` 目标与 `wasm-bindgen-cli`（版本不符时启动器给出精确安装命令） |
| `pnpm run dev:both` | 同时启动同一工作树的隔离桌面实例与浏览器预览（共享本次运行的隔离数据根/后端，各有独立端口；关闭桌面窗口或 Ctrl+C 一并清理） |
| `pnpm run dev -- --help` | 查看 `dev` 全部参数：`--log-level` / `--log-mode` / `--terminal-log-mode` / `--debug-log-mode` / `--perf-telemetry` / `--log-dir <dir>` / `--keep-logs` / `--web-dir <dir>` / `--open` / `--server-port` / `--web-port` |
| `cargo run -p adlo-rune -- --scene <scene> --tree <json>` | 直接运行无头场景（`shell` / `ready` / `wizard` / `workspace` / `terminal` / `browser` / `error`）；`--snap <png> --settle` 导出快照 |
| `cargo check -p adlo-rune --target wasm32-unknown-unknown` | 校验 Rune 壳 Web 端同源编译（真实浏览器预览用 `pnpm run dev:web`） |
| `pnpm run e2e:rune` | 构建 `adlo-rune` 后跑全部 7 个无头场景并校验 `--tree` 非空；`-- --skip-build` 或 `ADLO_RUNE_BIN` 复用二进制 |
| `pnpm run serve:server` | 启动独立 `adl-server`（`serve-adl-server.mjs`），供手工连接或端点调试 |
| `pnpm run rune:build[:release]` | 构建并暂存 `adlo-rune` / `adlo-media-session` / `adlo-pdf-render` |
| `pnpm run browser-engine:fetch-cef` / `browser-engine:assemble` / `browser-engine:package` | 拉取钉版 CEF、组装并打包浏览器引擎 stage |

Rune dev 进程与 `adl-server` 均由当前终端托管；长驻运行用 shell 工具的后台模式或重定向到 `$env:TEMP`。OS 级窗口/拖拽/视觉验收由用户手动完成，自动化只做无头树/日志/端点证据。

**每工作树隔离（`dev` / `dev:rune` / `dev:web` / `dev:both` 通用）：** 每次运行使用独立临时数据根（`--data-dir`）、独立 `ADL_STORAGE_LOCATOR_PATH`、独立随机 `adl-server` 端口与预览端口、独立日志目录；`ADL_INSTANCE_ID` 由当前工作树目录派生（如 `slot-1` → `com.adlo.app.slot-1`），不读写其它工作树的 `.adl-instance` / 日志 / 进程。日志默认写本次数据根 `logs/`（`--keep-logs` 保留，`--log-dir <dir>` 改落点）；启动器同时把子进程输出 tee 到 `adl-server.log` / `adlo-rune.log` / `web-preview.log` / `build.log` / `dev.log`。浏览器预览由预览服务器把本次 `adl-server` URL 注入页面 `window.__ADL_SERVER_URL__`，同一时间多工作树可各跑 desktop / web / both 互不影响。

## 环境变量

| 变量 | 用途 |
|------|------|
| `ADL_SERVER_URL` / `ADL_SERVER_PORT` | Rune 壳连接 `adl-server` 的地址或端口（启动器会自动注入） |
| `ADL_STORAGE_LOCATOR_PATH` | 覆盖 `storage-locator.json` 位置（隔离开发/测试数据根） |
| `ADL_LOG_DIR` / `ADL_LOG_LEVEL` / `ADL_CLI_LOG_MODE` / `ADL_TERMINAL_LOG_MODE` / `ADL_DEBUG_LOG_MODE` | 日志目录、级别与覆盖模式（见 [日志手册](../../docs/development/logs.md)） |
| `ADLO_THEME` / `ADLO_UI_LANG` | Rune 壳启动期主题/语言覆盖（运行期偏好经 `/app/preferences`） |
| `ADLO_BROWSER_ENGINE_SOCKET` / `ADLO_BROWSER_URL` | CEF 引擎本地 socket 路径与初始 URL |
| `ADLO_CEF_SOFTWARE=1` | 强制 CEF 软件 OSR 路径（排障用） |
| `ADLO_PDF_RENDER` / `ADLO_MEDIA_SESSION_BIN` | 辅助进程可执行文件覆盖（开发/测试） |
| `ADL_PERF_TELEMETRY=1` | 开发期开启自动性能遥测 |
| `RUST_LOG` | tracing 基础过滤硬上限（不是普通覆盖） |

## 测试与门禁

| 命令 | 说明 |
|------|------|
| `pnpm run check:fast` | 快检：comment-claims / rune-i18n / gen-rune-i18n --check / rust-dead-code / vendored-pristine / rust-pub-docs / script-lint |
| `pnpm run check:repo` | 仓库不变量聚合：docs-links / doc-source-paths / docs-index / readme-parity / brand / stale-terms / deleted-crates / vendored-pristine / tracked-ignored / context-budget / rust-platform-cfg / rust-pub-docs / gen-rune-i18n / kb-counts / kb-index / skills / script-lint / test:scripts / test:plugin-sdk / test:builtin-plugins / check:plugin-kernel |
| `pnpm run test:scripts` | 脚本与工具链 Node 测试（`node ./scripts/test-scripts.mjs`） |
| `pnpm run test:plugin-sdk` / `test:builtin-plugins` / `check:plugin-kernel` | 插件 SDK、内置插件与插件内核独立校验 |
| `cargo test -p <crate> [filter]` | 定向 Rust 测试；`cargo test -p adlo-rune --lib` 测 Rune 壳模型/界面 |
| `cargo test --workspace` / `cargo clippy --workspace --all-targets -- -D warnings` / `cargo fmt --all -- --check` | Rust 全量/风格检查（全量需用户批准） |
| `pnpm run check:all` | 全量门禁（check:repo + local/worktree/skills 对齐 + cargo fmt/clippy/check/test + notices:check）；必须获用户批准 |
| `pnpm run check:all:log` / `check:repo:log` / `cargo:clippy:log` + `pnpm run wait:logged -- --name <name>` | 长门禁落盘并等待；不要前台缓冲输出 |
| `pnpm run review:red-proof -- --test <test-file> --revert <source-file>` | 隔离副本删除性推演（Node/脚本测试与 Rust 测试），要求真实 RED |
| `pnpm run check:review-gate -- --phase r1\|r2` | 审查门禁快照检查 |

`check:changed`、`check:review:since`、`check:slice`、`dev:tauri`、`dev:preview`、`dev:browser`、`dev:status`、`dev:stop`、`e2e:build`、`e2e`（旧 Tauri/WDIO）与 `release:*`（旧打包链）均不存在，不要引用或补写兼容壳；现行 Rune 端入口是 `dev` / `dev:rune` / `dev:web` / `dev:both`。

## 提交钩子与日志

- `.husky/pre-commit`：Rune 快检子集（comment-claims、rune-i18n、gen-rune-i18n、rust-dead-code、source-hygiene、script lint、worktree session、Rust 安全/cfg/pub-docs、brand/stale-terms/deleted-crates/tracked-ignored、doc-source-paths/docs-links、readme-parity、cargo fmt、vendored-pristine、notices、脚本与插件测试按 staged 类别触发）。
- `.husky/pre-push`：dev 工具脚本语法、`check:repo`、`check-rust-changed.mjs`、`env_path_cli`、`check:fast`；`ADL_PREPUSH_FULL=1` 且获批准时跑 `check:all`。
- 长命令落盘：`pnpm run check:repo:log` / `check:all:log` 后用 `wait:logged`；或 `... > $env:TEMP\<name>.log 2>&1`。读日志用 `pnpm run log:tail -- --file <路径> --grep <模式> --tail <行数>` / read 工具。

## 打包与发布

| 命令 | 说明 |
|------|------|
| `pnpm run notices:generate` / `notices:check` / `notices:inspect` | 生成、离线校验、检查第三方声明 |
| `pnpm run build` / `rune:package:release` | 暂存 release 版 `adl-server`、`adlo-rune`、辅助进程、`resources/`、`ghostty-vt.dll` 与 `rune-manifest.json` |
| `pnpm run rune:nsis -- --package rune-app/package --build` | 生成 `.nsi` 并（带 `--build` 时）调用 `makensis` 构建安装包 |
| `pnpm run rune:sign -- --installer <exe> --seed <b64\|@file> --version <v>` | minisign 签名安装包 |
| `pnpm run rune:manifest -- --version <v> --installer <exe> --signature <b64\|@file>` | 生成双源 `latest.json` 与 `.sha256` |
| `pnpm run rune:verify-signature -- --installer <exe> --signature <file\|base64>` | 用 `rune.conf.json` 公钥离线验签 |
| `pnpm run rune:release -- --version <v> --installer <exe> --seed <b64\|@file> [--notes-file <path>]` | 一键签名、回验并生成 `.sig` / 双源 `latest.json` / `.sha256` / `rune-release.json` |
| `pnpm run check:release-notes -- <notes.md>` | 校验中英双语发布说明（每种 ≤4000 字符） |
| `pnpm run release:notes:collect -- --tag <tag>` | 收集区间 issue / PR / 提交 / 进度摘要 |
| `pnpm run push:both -- main` | 推送到 GitHub + Gitee 双远程 |

## 工作树、技能与治理

| 命令 | 说明 |
|------|------|
| `pnpm run worktree:env` / `worktree:align` / `worktree:merge` / `worktree:disk` / `worktree:sessions` / `worktree:session` | 并行工作树自检、对齐、合并、磁盘报告与会话登记（详见 `parallel-branch-development` 技能） |
| `pnpm run setup:worktree` | 新工作树初始化（hooks + CodeGraph + 本地 junction） |
| `pnpm run local-docs:sync` / `local-docs:check` | 本地规划文档跨树对齐（`--check` 只报告） |
| `pnpm run local-worktrees:sync -- --check` | 白名单本地副本同步/审计 |
| `pnpm run agents:mirror` / `-- --check` | `.agents/rules` 与 `.agents/skills` 三端镜像同步/校验 |
| `pnpm run skills:audit` / `apply` / `restore` / `mirror` / `lock` / `docs` / `verify` | 第三方技能维护（见 [技能维护](../../docs/development/skills.md)） |
| `pnpm run skills:worktrees:sync` / `skills:worktrees:check` | 工作树技能副本对齐/校验 |
| `pnpm run docs:index` / `check:docs-index` | 生成/校验进度月索引（root-cause-to-close / architecture-deepening） |
| `pnpm run ci:status` / `ci:logs` / `ci:watch` | 查看 GitHub Actions 状态与失败日志 |

## 调试与取证入口

| 入口 | 说明 |
|------|------|
| 无头场景树 | `cargo run -p adlo-rune -- --scene <scene> --tree <json>` 或 `pnpm run e2e:rune` |
| 应用日志 | `adl-server` debug 默认 `<worktree>/adlo/.adl-logs/`；`pnpm run dev` / `dev:web` / `dev:both` 写本次临时数据根 `logs/`（`--keep-logs` 保留、`--log-dir` 覆盖）；release `<data_root>/logs/` |
| 日志检索 | `pnpm run log:tail -- --file <路径> --grep <模式> --tail <行数>` |
| 后台/长任务 | `pnpm run run:logged -- start --name <name> --force -- <命令>` + `pnpm run wait:logged -- --name <name>` |
| CEF 引擎直测 | `adlo-browser-engine --cef-smoke <url> [profile] [timeout-ms]`（需 `--features cef` 构建）；`--describe` / `--verify-stage <dir>` |
| 端点与数据 | 从 `adl-server` 进程命令行读取 `--port` / `--data-dir`；`GET /app/info` 返回版本、数据根、日志目录；`/health` 健康检查 |
| 浏览器引擎/页面自动化（可选） | `adlo/scripts/ui-probe.mjs` / `cdp-eval.mjs` 仅用于真实网页（非 Rune 原生窗口）；Rune 壳无 DOM/CDP 可连 |
| 会话证据 | [session-evidence.md](../../docs/agents/session-evidence.md)、[日志手册](../../docs/development/logs.md) |

## 相关规则

- [quality-gates.md](./quality-gates.md) — 验收命令与失败处理
- [mandatory-testing.md](./mandatory-testing.md) — 结束验收流程
- [dev-rules.md](./dev-rules.md) — 代理交互与代码修改规则
