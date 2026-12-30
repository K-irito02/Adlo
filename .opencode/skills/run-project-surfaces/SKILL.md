---
name: run-project-surfaces
description: 启动与验证 Adlo 的 Rune 运行界面：按工作树隔离的桌面开发实例、wasm32 浏览器预览与双端同时启动（独立数据根/端口/日志）、wasm32 编译检查、无头场景与 e2e:rune；统一管理子进程生命周期。当用户要求运行、启动或预览应用时使用。
---

# 启动项目界面

Adlo 只有一套界面源码：`adlo/rune-app/src`（桌面与 wasm32 同源）。桌面、浏览器预览与双端共用同一个启动器 `adlo/scripts/run-rune-surface.mjs`；旧 Tauri/Vite 流程（`dev:tauri` / `dev:preview` / `dev:browser` / `dev:status` / `dev:stop` 与 `run-project-surface.mjs`）已删除，现行的 `dev` / `dev:web` / `dev:both` 是 Rune 入口。

## 可用入口

| 模式 | 命令（在 `adlo/` 执行） | 行为 |
| --- | --- | --- |
| 桌面开发（默认） | `pnpm run dev`（或 `dev:rune`） | 构建 `adl-server` 与 `adlo-rune`（`--no-build` 可复用已有二进制），在系统临时目录创建隔离数据根、locator 与日志目录，启动 `adl-server --port 0 --data-dir <runDir>`；读取 `AD_SERVER_PORT` 后打印 `[rune-dev] server=http://127.0.0.1:<port>`，再以 `ADL_SERVER_URL` 运行 `adlo-rune`；退出时清理 server、app 与临时目录 |
| 浏览器预览 | `pnpm run dev:web` | 同样启动隔离 `adl-server`，并构建 wasm32（`cargo build -p adlo-rune --lib --target wasm32-unknown-unknown` + 与 `Cargo.lock` 同版本的 `wasm-bindgen --target web`）到本次数据根 `web/`；在 `127.0.0.1:0` 启动静态预览服务并把本次 server URL 注入页面 `window.__ADL_SERVER_URL__`，打印 `[rune-dev] web=http://127.0.0.1:<port>/`；Ctrl+C 退出并清理 |
| 双端同时 | `pnpm run dev:both` | 同一命令内先构建/启动一份隔离 `adl-server`，再同时启动浏览器预览与桌面窗口；关闭桌面窗口或 Ctrl+C 一并清理（同一工作树的桌面与预览共享本次隔离后端，各自端口独立） |
| Web 编译检查 | `cargo check -p adlo-rune --target wasm32-unknown-unknown` | 只做编译检查；真实浏览器验证用 `pnpm run dev:web`（或 `dev:both`） |
| 单场景无头 | `cargo run -p adlo-rune -- --scene <scene> --tree <json> [--settle]` | 运行 `shell`/`ready`/`wizard`/`workspace`/`terminal`/`browser`/`error` 之一并输出渲染树；`--snap <png>` 导出快照 |
| 无头 E2E | `pnpm run e2e:rune` | 构建 `adlo-rune` 后逐一运行 7 个场景并校验 `--tree` 非空；`-- --skip-build` 或 `ADLO_RUNE_BIN` 复用二进制 |

所有命令从**当前工作树**的 `adlo/` 目录执行；先在仓库根用 `git rev-parse --show-toplevel` 确认位置，不要使用其它工作树或主工作树的路径。不要在 `adlo/` 内重复 `--dir adlo`（会解析成 `adlo/adlo`）。

## 隔离与日志参数

- **每工作树隔离**：每次运行使用独立临时数据根（`--data-dir`）、`ADL_STORAGE_LOCATOR_PATH`、随机 `adl-server` 端口与预览端口、独立日志目录，且 `ADL_INSTANCE_ID` 由当前工作树目录派生（如 `slot-1` → `com.adlo.app.slot-1`，`ADL_INSTANCE_ID` 可显式覆盖）。同一台机器上多个工作树可同时运行 desktop / web / both，互不共享数据、端口、日志或进程目标；不要按进程名批量结束 `adl-server` / `adlo-rune`，按启动输出的 data/logs/pid 定位本工作树实例。
- **日志开关**（传给隔离 `adl-server` 并转发到日志目录）：`--log-level <error|warn|info|debug|trace>`、`--log-mode <overwrite|append|multi>`、`--terminal-log-mode <...>`、`--debug-log-mode <...>`、`--perf-telemetry`；环境变量（`ADL_LOG_LEVEL` / `ADL_CLI_LOG_MODE` 等）同样生效，`RUST_LOG` 仍是基础过滤硬上限。
- **日志落点**：默认 `本次数据根/logs/`（启动行 `[rune-dev] logs=<dir>`；`--keep-logs` 退出后保留，`--log-dir <dir>` 显式指定并保留）；同时 tee 子进程输出：`adl-server.log`（server stdout/stderr）、`adlo-rune.log`（桌面 stdout/stderr）、`web-preview.log`（预览服务请求）、`build.log`（构建输出）、`dev.log`（启动行）；`adl-server` 自己的固定/会话日志也在同一 `logs/` 下（`adl-server-logs*.txt`，`--log-mode multi` 时含时间戳会话文件）。
- **浏览器预览前置**：当前工具链需装 `wasm32-unknown-unknown`（`rustup target add wasm32-unknown-unknown`）与匹配 `adlo/Cargo.lock` 的 `wasm-bindgen-cli`（启动器会检查版本并打印精确的 `cargo install wasm-bindgen-cli --version <版本> --locked` 命令）；首次 wasm 构建耗时较长，后续增量。`--web-dir <dir>` 可直接复用已构建的静态预览目录，`--open` 自动打开浏览器预览 URL。
- **共享全局 `CARGO_TARGET_DIR` 禁止**：各工作树使用各自 `target/`；如环境显式设置 `CARGO_TARGET_DIR`，启动器按其解析二进制路径，但并行工作树不应共享该目录。

## 启动与停止

- **启动**：`pnpm run dev` / `dev:web` / `dev:both` 会持续运行；用 OpenCode shell 时用 `background` 模式或重定向到 `$env:TEMP` 日志，不要在前台等待。启动成功判据是 `[rune-dev] server=http://127.0.0.1:<port>`，浏览器模式另有 `[rune-dev] web=http://127.0.0.1:<port>/`；桌面模式随后出现 Rune 窗口，`dev:both` 两者都有。
- **停止**：由启动器响应 `Ctrl+C` / 进程终止并清理本工作树启动的子进程与临时数据根；若被硬杀，按启动行 `data=<runDir>` 与 `adl-server` 命令行里的 `--data-dir` 精准结束本工作树进程，不要按进程名称误杀其它工作树或安装版实例。
- **前置**：Rust 工具链可用（`cargo`），必要时补 `$env:Path = "$env:USERPROFILE\.cargo\bin;$env:Path"`；浏览器预览另需浏览器 WebAssembly JSPI 支持（当前 Edge/Chrome），无 WebGPU 时 Rune 自动走 CPU fallback；桌面浏览器功能需要已安装 CEF 宿主依赖（见 `env-cef` runbook）。

## 规则

- 浏览器预览地址是当前运行注入的 loopback 地址（`127.0.0.1:<随机端口>`），不是可分享链接；不同工作树/不同运行端口不同。
- 启动后**不要替用户**操作真实窗口或浏览器页面；需要真实渲染/交互证据时，交给用户按编号步骤确认，或先用无头场景 `--tree` / 浏览器预览 + CDP 探针核对。
- 验证桌面模式时确认 `adlo-rune`、`adl-server` 进程实际存活且属于本工作树；验证浏览器预览时确认页面已从注入的 `server` 请求 `/health`、`/env/status` 且 canvas 已挂载（或查看 `web-preview.log` 200 记录）。
- 不要引用已删除的 Tauri/Vite 命令与 `VITE_*` 前端环境变量；Wasm 端连接地址只来自预览注入的 `window.__ADL_SERVER_URL__`（原生桌面来自 `ADL_SERVER_URL` / `ADL_SERVER_PORT`），未注入时明确显示未配置状态。

## 故障排查

见 [references/troubleshooting.md](./references/troubleshooting.md)。

## 相关

- 实现：`adlo/scripts/run-rune-surface.mjs`、`adlo/scripts/rune-web-preview.mjs`、`adlo/scripts/e2e-rune.mjs`
- 宿主能力与参数：`adlo/rune-app/README.md`
- 常用命令速查：[commands.md](../../rules/commands.md)
- 并行工作树隔离：[parallel-branch-development](../parallel-branch-development/SKILL.md)
