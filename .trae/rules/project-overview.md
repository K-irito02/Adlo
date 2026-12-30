---
description: Project overview, dual-root structure, tech stack, and source of truth locations
alwaysApply: true
---

# 项目总览

## 项目身份

| 维度 | 说明 |
|------|------|
| 项目名称 | Adlo（中文名：阿洛） |
| 项目类型 | 桌面应用宿主（Rust + Rune 桌面/Web 同源壳 + `adl-server` 后端） |
| 桌面/Web 壳 | Rune（Rust 原生，同一份 `rune-app/src` 面向桌面与 wasm32） |
| 浏览器 | 桌面 CEF 158.1.0 OSR sidecar（`adlo/browser-engine`）；Web 端 iframe 受限降级 |
| 终端 | libghostty-vt 后端引擎 + Rune 原生帧渲染 |
| 包管理 | pnpm（脚本/工具链）/ Cargo（Rust） |
| 最低版本 | Node.js 24.15+, Rust 1.85+, pnpm 12.x+ |

Tauri 2.x、React/Vite/Zustand 前端、`adlo/src-tauri`、`adlo/frontend` 与 WebView2 浏览器均已移除（ADR 0071/0074），不要再作为现行技术栈描述或新增代码入口。

## 双根结构

仓库根（规划与治理）+ `adlo/`（Rust + Rune 实现工作区）；目录职责与本地 `references/` 说明见 [AGENTS.md](../../AGENTS.md)。

## 架构层级

```
┌─────────────────────────────────────────────────────┐
│  Rune 壳 (adlo/rune-app, desktop + wasm32 同源)      │
│  ├─ 状态/领域模块: lib.rs State × shell/workspace/   │
│  │  editor/terminal/browser/settings/harness/periph  │
│  ├─ UI: 主题 token + i18n 词表 + 原生组件            │
│  └─ transport.rs: HTTP/WS 客户端                     │
├─────────────────────────────────────────────────────┤
│  adl-server HTTP/WS（本机 127.0.0.1，Result<T,AppError>）│
├─────────────────────────────────────────────────────┤
│  Rust 领域 crate + browser-engine sidecar            │
│  ├─ workspace / pty / change-engine / browser / env  │
│  └─ storage(SQLite) / logging / errors / types       │
└─────────────────────────────────────────────────────┘
```

## 双端架构

| 模式 | 引擎 | 终端 | 客户端 |
|------|------|------|--------|
| Rune 桌面 | Rune 原生窗口 + `adl-server` + CEF sidecar `/pty` WS | Rust `adl-server`（libghostty-vt + adl-pty） | `rune-app/src/transport.rs` |
| Rune 浏览器（wasm32） | 同一份 `rune-app/src` 编译到 wasm32 + `adl-server` | 同桌面引擎与 `/pty` WS（需 `adl-server` 可达） | `rune-app/src/transport.rs` |
| 测试/无头 | `adlo-rune --scene <scene> --tree` | 无头场景/模型测试，不模拟真实输出 | 场景树断言 |

## 任务路由

| 任务类型 | 默认检索位置 |
|----------|--------------|
| Rune 壳状态/界面/i18n/主题 | `adlo/rune-app/src/`、`adlo/rune-app/i18n/catalog.json` |
| 后端与 HTTP/WS 端点 | `adlo/crates/server/`、`adlo/crates/*/` |
| CEF 浏览器引擎 | `adlo/browser-engine/src/` |
| 环境/诊断/runbook | `adlo/crates/adl-env/`、`adlo/resources/runbooks/` |
| 打包/发布/门禁脚本 | `adlo/scripts/` |
| 项目形态/路由/治理 | 根目录 `AGENTS.md`、`RULES.md` |
| 架构设计 | `docs/architecture/current/` |

## 相关文件

- [AGENTS.md](../../AGENTS.md) — 治理规则、编码规范
- [SKILLS.md](../../SKILLS.md) — 技能系统（来源分类、三技能目录、同步规则、技能摘要）
- [CONTRIBUTING.md](../../CONTRIBUTING.md) — 贡献指南
- [GLOSSARY.md](../../GLOSSARY.md) — 领域术语表
- [CONTEXT.md](../../CONTEXT.md) — 架构与实现说明
- [SECURITY.md](../../SECURITY.md) — 安全策略
- [commands.md](./commands.md) — 常用命令速查
