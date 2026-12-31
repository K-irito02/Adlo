# Adlo 目标架构总览

> 状态：设计已定（2026-12-31），具体实现按 M0/M1 规格与工单逐片落地。领域术语以 [GLOSSARY.md](../GLOSSARY.md) 为准，目录与依赖细则见 [module-layout.md](./module-layout.md)，关键决策见 [adr/](../adr/)。

## 1. 目标与边界

- **产品**：本地优先的桌面工作环境（工作区、编辑器、终端、浏览器、环境与 Harness 管理）。
- **平台**：Windows 桌面与 Web（wasm32）先作为一等公民；架构按 mac、Linux 与移动端分层设计。移动端定位为 Rune 原生加响应式 Web 的轻量远程客户端，通过局域网直连 `adlo-server` 加配对 token 起步，协议预留 TLS 与中继。
- **对等**：功能与工作流等价是硬门槛；视觉与交互允许新设计（起点沿用旧版中性灰与亮暗气质），有意差异写入 [功能对等账本](../parity/feature-ledger.md)。
- **旧版**：`main` 与 `slot-2` 的旧 Tauri + React 桌面仅作只读 Oracle 与回退，不进入新代码。
- **从零起步**：旧 Rune/后端源码已归档到备份并移出实现目录；新骨架由 M0 工单从空 workspace 建立。

## 2. 分层与依赖方向

```text
┌─────────────────────────────────────────────────────────────┐
│ apps: adlo-rune (Rune UI: 桌面 + wasm32)                    │
│   app → shell / features → kit / design                     │
│   features → platform / transport (端口)                    │
└──────────────────────────┬──────────────────────────────────┘
                           │ HTTP/JSON + WebSocket (adlo-protocol)
┌──────────────────────────▼──────────────────────────────────┐
│ adlo-server (薄进程：配置/装配/路由/认证/日志/生命周期)        │
│   → adlo-adapters → adlo-domain                            │
└──────────────────────────┬──────────────────────────────────┘
                           │
                ┌──────────▼──────────┐
                │ adlo-adapters       │
                │ sqlite / fs / git   │
                │ pty / cef / system  │
                │ http client / ...   │
                └──────────┬──────────┘
                           │ 端口 (trait)
                ┌──────────▼──────────┐
                │ adlo-domain         │
                │ 纯领域模型与用例     │
                └─────────────────────┘
```

### 依赖规则（必须可由脚本或审查检查）

1. `adlo-protocol` 不依赖 `adlo-domain`、`adlo-adapters`、`adlo-server` 或 UI；只放共享 DTO、事件、错误码与 schema 版本。
2. `adlo-domain` 不依赖 `adlo-adapters`、`adlo-server` 或 Rune；只允许纯 Rust 领域逻辑与端口 trait，不做文件、网络或系统调用。
3. `adlo-adapters` 依赖 `adlo-domain`（实现端口），仅在需要共享类型时依赖 `adlo-protocol`；不依赖 `adlo-server`。
4. `adlo-server` 依赖 `adlo-adapters`、`adlo-domain` 与 `adlo-protocol`；只做装配、路由、认证、生命周期与错误映射，不写业务规则。
5. `adlo-rune` 只通过 `transport`（HTTP/WS 加 `adlo-protocol`）访问后端，不直接读写 SQLite 或系统能力；平台原生能力经 `platform` 端口实现。
6. UI 内部：`features` 之间禁止互相依赖；共享能力上移 `kit`、`design`、`platform`，或经 `app` 事件协调；`kit` 与 `design` 不依赖 `features`。

## 3. Workspace 结构

```text
adlo/
  Cargo.toml                 # workspace
  crates/
    adlo-protocol/           # 契约、类型、事件、错误
    adlo-domain/             # 领域模型与用例（内部按域模块）
    adlo-adapters/           # 具体适配器
    adlo-server/             # 薄服务进程（bin: adlo-server）
  rune-app/                  # Rune UI（pkg: adlo-rune，bin: adlo）
  docs/                      # 本目录
  scripts/                   # 新脚本（验证/构建/对比）
  resources/                 # 内嵌资源（runbook、基线、图标等）
```

## 4. 运行时与协议

- **本地桌面**：`adlo`（Rune UI）连接本机 `adlo-server`（随机 loopback 端口，可用 `ADLO_SERVER_URL` 或 `ADLO_SERVER_PORT` 指定）。`adlo-server --port 0 --data-dir <dir>` 启动并上报地址。
- **Web/wasm**：同一 `adlo-rune` 源码编译 wasm32，预览服务注入 `window.__ADLO_SERVER_URL__`。
- **远程/移动**：`adlo-rune` 或移动客户端连接局域网内桌面 `adlo-server`；M0 起协议包含 `protocolVersion` 与配对 token 预留，远程连接与 TLS 在后续切片实现。
- **协议**：HTTP/JSON 资源接口加 WebSocket `/api/v1/events` 事件流，统一事件信封 `{ protocolVersion, type, requestId?, payload }`。R0 起壳 UI 状态通过 `GET/PUT /api/v1/ui-state` 保存（revision 单调，见 ADR 0012）。
- **认证边界**：本地 loopback 默认信任本机 token/会话；远程连接需配对 token；敏感能力只在 `adlo-server` 侧执行。

环境变量统一使用 `ADLO_*`（如 `ADLO_SERVER_URL`、`ADLO_SERVER_PORT`、`ADLO_DATA_DIR`、`ADLO_LOG_DIR`、`ADLO_LOG_LEVEL`、`ADLO_THEME`、`ADLO_LANG`）。

## 5. Rune UI 状态与异步模型

- **单一根 State**：`AppState { shell, settings, environment, ... }`，各域状态为子结构。
- **纯 Update / Reducer**：`fn update(state: &mut AppState, action: Action)` 只改状态，不做 I/O；领域 crate 内的业务用例与校验同样保持纯函数优先。
- **Effects**：`enum Effect { Http(..), Ws(..), Platform(..), SpawnTask(..) ... }`；帧外由 effect executor 执行，通过 `rune::Latest`、task 或代际 ID 回传事件，再进入纯 Update。
- **显式状态机**：对话框、首启向导、环境安装任务、保存冲突、终端与浏览器生命周期等复杂流程用 enum 状态机加 `Attempt` 或请求 ID 防陈旧响应。
- **测试**：状态转换纯函数单测；`Runtime` 无头驱动点击与脚本加 accessibility JSON；transport 使用 mock 或真实服务契约测试。

## 6. 设计系统与 UI 技术

- **基线**：`rune-kit` / `rune-kit-core`（钉 Rune rev；按需启用 feature）加 `design` 层的 Adlo 主题与 `KitExt` 扩展 token；`kit` 作为应用级 facade 隔离上游 API 变更。
- **视觉基线**：R0 起旧版 slot-2 UI/UX 是硬基线（[ADR 0011](../adr/0011-legacy-ui-ux-hard-baseline.md)）：沿用旧版中性灰与亮暗主题、字体/图标、几何与交互流程（亮 `#f8f8f8` / `#222222` / `#2563eb`，暗 `#141414` / `#d8d8d8` / `#60a5fa` 等）；组件画廊仍用于组件状态验收，不能作为偏离旧版布局的豁免。细节见 [设计系统基线](../design-system/README.md)。
- **主题与语言**：亮、暗、跟随系统；`zh-CN` / `en-US`；文案 key 化，动态数据不翻译。
- **移动与窄屏**：壳区域按断点重排或折叠；触控目标、滚动、手势与键盘快捷键分级支持。

## 7. 数据与存储

- **全新数据根**：独立于旧 `adl` 或旧应用数据，不读取旧格式、不提供旧数据导入器；schema 版本化，后续按新版本迁移。
- **新前缀**：数据目录默认放在系统应用数据目录的 `Adlo/`（如 Windows `%APPDATA%\Adlo`），允许 `ADLO_DATA_DIR` 覆盖；具体落点与测试以 M0 规格为准。
- **持久化**：SQLite（WAL）加原子配置文件；偏好、会话、环境来源与壳 UI 状态（`ui-state.json`，见 ADR 0012）由 `adlo-server` 拥有，UI 不直接接触磁盘。

## 8. 验证与质量

- **验证基座（M0 建立）**：
  - [功能对等账本](../parity/feature-ledger.md)。
  - Rune 无头场景、脚本与截图回归（`--scene` / `--tree` / `--snap` / `--script`）。
  - 组件画廊与主题亮暗截图回归。
  - 旧桌面 Oracle 与新版自动像素对比脚本（生成差异报告；因新设计允许，差异不是硬失败，需记录允许差异或回看）。
  - 后端协议契约测试（真实 `adlo-server` 加临时数据根）与领域纯函数单测。
  - 快速本地检查命令（格式、clippy、单测、脚本检查）。
- **质量门禁**：每个切片必须有可执行验收证据；实现完成后按正确性（Spec + Standards）与清理两轮审查，再同步文档、清理归档。
