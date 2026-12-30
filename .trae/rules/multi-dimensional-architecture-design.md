---
description: 多维度架构（代码 / 数据 / 安全 / 部署·运行 / 接口·网络 / 性能·可维护性）事实总览与规则汇聚入口
globs: adlo/**
alwaysApply: false
---

# 多维度架构设计

本项目是**单仓库、多维度**的桌面应用：Rust 后端（`adl-server` + 领域 crate）+ Rune 桌面/Web 同源壳（`adlo/rune-app`）+ CEF OSR 浏览器引擎（`adlo/browser-engine`）。Tauri/React 前端已移除（ADR 0071/0074）。

## 事实总览

- **形态**：双根结构（根治理 + `adlo/` 实现）；桌面与 wasm32 共用 `rune-app/src/`。
- **进程/层**：`adlo-rune` 原生壳 + 独立 `adl-server`（`crates/server`，axum HTTP/WS）+ `adl-browser-engine` sidecar（本地 socket）+ 辅助进程（`adlo-media-session` / `adlo-pdf-render`）。
- **状态**：Rune 壳真源为 `rune-app/src/lib.rs` 的 `State` 与各域状态模块（`shell`/`workspace`/`editor`/`terminal_ui`/`browser` 等），跨进程数据走 `transport.rs`；服务端业务真相在 SQLite 与领域 crate。
- **桥接**：业务能力统一走 `adl-server` HTTP/WS 端点；CEF 走 `browser-engine/src/wire/` 本地 socket 线协议。桌面能力在 Web 端明确降级。

## 数据

- SQLite（`crates/storage` / `crates/kernel`）为权威持久化；schema 迁移在 `crates/migration/`。
- 数据根由 `StoragePaths` / locator 解析；启动迁移在打开 DB/日志句柄前执行（[存储](../../docs/architecture/current/storage.md)）。
- 连接与开关有版本/可恢复策略；审计、运行日志、快照与凭据分层。

## 安全

- 本地回环 `adl-server`、类型化端点与 `Result<T, AppError>`；Rune 客户端不直连文件系统/进程/SQL/密钥。
- 凭据只经 `crates/credential/`；秘密不入普通配置与日志。
- CEF 站点权限规则、CRX3 验签与引擎必需文件校验；见 [builtin-browser.md](../../docs/architecture/current/builtin-browser.md)、[SECURITY.md](../../SECURITY.md)。

## 部署·运行

- 打包：`adlo/scripts/package-rune.mjs`（`rune:package[:release]`）→ `package-rune-nsis.mjs --build`（`rune:nsis`）→ `rune:release`（minisign + 双源 `latest.json`）。
- 开发：`pnpm run dev` 启动隔离 `adl-server` 后运行 `adlo-rune`（`dev:web` 浏览器预览、`dev:both` 双端，均按工作树隔离数据/端口/日志）；无头回归 `pnpm run e2e:rune`。
- 发布更新经 `rune.conf.json` 的 minisign 公钥校验（[update.md](../../docs/architecture/current/update.md)）。

## 接口·网络

- `adl-server` 端点返回 `Result<T, AppError>`，前端/客户端不直接拿裸字符串错误。
- CEF sidecar 线协议有版本与能力位握手（`Hello`/`Ready`）；无生产者的 `SharedFrame` 仅保留兼容形状。
- 网络请求（下载源/更新/代理）统一经 `crates/download-source` 与受控配置。

## 性能·可维护性

- 长命令用 `:log` 包装或重定向落盘后读尾；Rust 阻塞 I/O 用 `spawn_blocking`，后台任务有界。
- PTY/WS 有界队列与背压；引擎帧（D3D11 回读）与图片缓存有界。
- 参数化门禁与棘轮（`governance-gate-script-ratchet.md`）保持债务不增；文档与代码同提交同步。
