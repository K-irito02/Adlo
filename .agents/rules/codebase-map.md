---
description: 代码地图：Cargo 工作区、Rune 壳、browser-engine、包列表与索引策略
globs: adlo/**
alwaysApply: false
---

# 代码地图

```text
adlo/
├── Cargo.toml              # Rust workspace 根（crates + browser-engine + rune-app）
├── crates/                 # Rust 领域与服务 crate
├── rune-app/               # Rune 桌面/Web 同源壳 + 无头场景 + i18n 词表
├── browser-engine/         # CEF 158.1.0 OSR sidecar（本地 socket 线协议）
├── packages/               # builtin-plugins、plugin-sdk
├── resources/              # env-baseline.json / env-deps.json / cef-required-files.json / runbooks / conpty / libghostty-vt
├── public/                 # 设计规范等静态资料
└── scripts/                # 门禁、打包发布、审查、工作树与调试脚本
```

## Rust crates

| 领域 | crate / 入口 | 职责 |
|------|--------------|------|
| 服务端与协议 | `adlo/crates/server/` | axum HTTP/WS 路由、handlers、`terminal_engine`、`pty_ws`、启动迁移与内置插件播种 |
| 类型/内核/错误 | `adlo/crates/types/`、`adlo/crates/kernel/`、`adlo/crates/errors/` | 跨进程契约类型、存储路径/配置/事件、`AppError` |
| 存储与迁移 | `adlo/crates/storage/`、`adlo/crates/migration/` | SQLite 实体表、CRUD、迁移与清理 |
| 工作区与编辑 | `adlo/crates/workspace/`、`outline/`、`change-engine/`、`fs-ops/` | 检测/打开、树/搜索、watcher、Git、补丁/检查点 |
| 终端 | `adlo/crates/pty/`、`ghostty-vt/`、`rust-pty/` | PTY 会话/合批背压、libghostty-vt 引擎与 ConPTY 宿主 |
| 浏览器/宿主 | `adlo/crates/browser/`、`webapp-host/`、`plugin/` | 站点元数据/下载记录、webapp 托管、插件内核 |
| 环境/更新/凭据 | `adlo/crates/adl-env/`、`adl-hosted/`、`update/`、`credential/`、`download-source/` | 环境依赖检测/安装、宿主版本、更新、凭据与下载源 |
| 外围能力 | `adlo/crates/clipboard/`、`sysmon/`、`ci-status/`、`harness-version/`、`translate/`、`fxtranslate/` | 剪贴板、系统监控、CI 状态、harness 版本管理、翻译 |

## Rune 壳（`adlo/rune-app/src/`）

| 文件 | 职责 |
|------|------|
| `lib.rs` | `State` 真源、壳根视图、事件与命令分派、无头入口 |
| `main.rs` / `transport.rs` | 进程入口与 `adl-server` HTTP/WS 客户端、操作队列 |
| `shell.rs` / `components.rs` | 壳布局状态（中心/面板/设置组）与公共组件 |
| `workspace.rs` / `workspace_ui.rs` / `workspace_events.rs` | 工作区、文件树、Git 变更、文件预览与 watcher 事件 |
| `editor.rs` / `editor_ui.rs` / `patch.rs` / `patch_ui.rs` | 编辑器、差异/媒体/PDF 预览、补丁审查 |
| `terminal.rs` / `terminal_ui.rs` | `/pty` 协议客户端、终端多标签/分屏渲染与会话恢复 |
| `browser.rs` | CEF 本地 socket 客户端、书签/历史/站点规则/CDP 账本/截图 |
| `settings_ui.rs` / `harness.rs` / `harness_ui.rs` / `periph.rs` / `periph_ui.rs` | 设置全集、DSH/OpenCode 版本管理、剪贴板/系统监控/插件/更新/关于 |
| `theme.rs` / `i18n.rs` / `i18n_catalog.rs` / `i18n/catalog.json` | 语义 token 主题与 zh-CN/en-US 词表 |
| `commands.rs` / `model.rs` | 快捷键命令注册表、服务端快照模型 |
| `update.rs` / `background_asset.rs` / `default_browser.rs` / `port_scan.rs` / `media_session.rs` / `single_instance.rs` | 更新、背景素材、默认浏览器、端口扫描、媒体会话、单实例 |

浏览器引擎位于 `adlo/browser-engine/src/`（`main.rs`、`cef_runtime.rs`、`server.rs`、`engine_state.rs`、`wire/`、`browser_data.rs`、`downloads.rs`、`extensions.rs`、`shared_texture_readback.rs`）。

## 脚本与资源

- 门禁与工具：`adlo/scripts/`（`check-*.mjs`、`review-*.mjs`、`worktree-*.mjs`、`skills-*.mjs`、`agents-mirror.mjs`、`run-rune-surface.mjs`、`e2e-rune.mjs`、`ui-probe.mjs`、`cdp-eval.mjs` 等）。
- 打包发布：`adlo/scripts/build-rune.mjs`、`package-rune.mjs`、`package-rune-nsis.mjs`、`rune-manifest.mjs`、`rune-sign.mjs`、`rune-verify-signature.mjs`、`rune-release.mjs`、`package-browser-engine.mjs`、`fetch-cef-build.mjs`、`assemble-browser-engine-stage.mjs`。
- 环境资源：`adlo/resources/`（`env-baseline.json`、`env-deps.json`、`cef-required-files.json`、`runbooks/`、`conpty/`、`libghostty-vt/`）。

## 已删除实现

`adlo/src-tauri/`、`adlo/frontend/`、`adlo/e2e/` 与 WebView2 浏览器模块已删除。涉及这些路径的历史文档/注释只能作为历史说明并标注 legacy，不能作为现行入口。

## 索引策略

- 符号/调用链/影响面用 CodeGraph（`adlo/.codegraph/`），字面量用 grep，单文件细节用 read。
- 架构落点与边界见 `docs/architecture/current/`；本文件只维护目录地图，不复制功能清单。
