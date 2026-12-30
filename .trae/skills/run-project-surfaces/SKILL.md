---
name: run-project-surfaces
description: 启动与验证 Adlo 的 Rune 运行界面：桌面开发实例（隔离 adl-server + adlo-rune）、wasm32 编译检查、无头场景与 e2e:rune；统一管理子进程生命周期。当用户要求运行、启动或预览应用时使用。
---

# 启动项目界面

Adlo 现在只有一套界面源码：`adlo/rune-app/src`（桌面与 wasm32 同源）。Tauri/Vite `dev:tauri` / `dev:preview` / `dev:browser` / `dev:both`、`dev:status` / `dev:stop` 与 `run-project-surface.mjs` 均已删除。

## 可用入口

| 模式 | 命令（在 `adlo/` 执行） | 行为 |
| --- | --- | --- |
| 桌面开发（默认） | `pnpm run dev`（或 `dev:rune`） | `scripts/run-rune-surface.mjs` 执行 `cargo build -p adl-server`，在系统临时目录创建隔离数据根并启动 `adl-server --port 0 --data-dir <tmp>`，读取 `AD_SERVER_PORT` 后打印 `[rune-dev] server=http://127.0.0.1:<port>`，再以 `ADL_SERVER_URL` 运行 `cargo run -p adlo-rune`；应用退出时清理 server 与临时目录 |
| Web 编译检查 | `cargo check -p adlo-rune --target wasm32-unknown-unknown` | 校验同一份 Rune 源码可编译到 wasm32；Web 端需要真实 `adl-server` 可达 |
| 单场景无头 | `cargo run -p adlo-rune -- --scene <scene> --tree <json> [--settle]` | 运行 `shell`/`ready`/`wizard`/`workspace`/`terminal`/`browser`/`error` 之一并输出渲染树；`--snap <png>` 导出快照 |
| 无头 E2E | `pnpm run e2e:rune` | 构建 `adlo-rune` 后逐一运行 7 个场景并校验 `--tree` 非空；`-- --skip-build` 或 `ADLO_RUNE_BIN` 复用二进制 |

所有命令从**当前工作树**的 `adlo/` 目录执行；先在仓库根用 `git rev-parse --show-toplevel` 确认位置，不要使用其它工作树或主工作树的路径。不要在 `adlo/` 内重复 `--dir adlo`（会解析成 `adlo/adlo`）。

## 启动与停止

- **启动**：`pnpm run dev` 会持续运行；用 OpenCode shell 时用 `background` 模式或重定向到 `$env:TEMP` 日志，不要前台等待超时。启动成功的判据是 `[rune-dev] server=http://127.0.0.1:<port>`，随后 `cargo run -p adlo-rune` 启动桌面窗口。
- **停止**：由启动器响应 `Ctrl+C` / 进程终止并清理 `adl-server` 与临时数据根；若进程被硬杀，按 `adl-server` 命令行里的临时 `--data-dir` 定位并结束对应进程，不要按进程名误杀其它工作树实例。
- **数据隔离**：dev 启动器使用临时数据根（`ADL_STORAGE_LOCATOR_PATH` / `ADL_LOG_DIR` 指向其中），不触碰安装版数据根。需要固定数据根或单独调试后端时，先运行 `pnpm run serve:server`（`serve-adl-server.mjs`）并手动设置 `ADL_SERVER_URL` 运行 `cargo run -p adlo-rune`。
- **前置**：Rust 工具链可用（`cargo`），必要时补 `$env:Path = "$env:USERPROFILE\.cargo\bin;$env:Path"`；浏览器功能需要已安装 CEF 宿主依赖（见 `env-cef` runbook）。

## 规则

- 启动后不要把内部临时 URL 当作可分享链接；Rune 桌面是原生窗口，没有浏览器预览页。
- 启动后**不要替用户**操作真实窗口；需要真实渲染/交互证据时，交给用户按编号步骤确认，或先用无头场景 `--tree` 核对结构。
- 验证桌面模式时确认 `adlo-rune` 与 `adl-server` 进程实际存活（`Get-Process adlo-rune, adl-server` 或启动行），不要仅凭命令退出就认为启动成功。
- 验证 Web 端编译/降级时使用 wasm32 编译检查与真实 `adl-server` 端点；不要引用已删除的 `VITE_*` 前端环境变量。

## 故障排查

见 [references/troubleshooting.md](./references/troubleshooting.md)。

## 相关

- 实现：`adlo/scripts/run-rune-surface.mjs`、`adlo/scripts/e2e-rune.mjs`
- 宿主能力与参数：`adlo/rune-app/README.md`
- 常用命令速查：[commands.md](../../rules/commands.md)
