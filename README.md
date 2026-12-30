# Adlo · 阿洛

中文 | [English](./README.en.md)

把工作区、编辑器、终端与内置浏览器收进同一个窗口的桌面应用。

GitHub：[发布页](https://github.com/K-irito02/Adlo/releases/latest) · [问题反馈](https://github.com/K-irito02/Adlo/issues)  
Gitee：[发布页](https://gitee.com/K_irito/Adlo/releases) · [问题反馈](https://gitee.com/K_irito/Adlo/issues)

![Adlo 主界面](./docs/assets/screenshots/main-zh-CN.png)

## 它是什么

Adlo · 阿洛 是基于 Rust + Rune 构建的桌面应用。打开一个工作区后，可以在同一界面里查看文件树、编辑代码、运行终端命令、浏览网页，并审阅 Git 变更。

## 主要能力

### 工作区与编辑器

- 多工作区管理、文件树、大纲解析
- 文件检索：分页结果窗口、忽略规则、按工作区绑定
- Rune 文本编辑器、文件预览、差异查看（inline / side-by-side）
- Markdown 预览内嵌图片 / 音频 / 视频 / PDF（相对路径、工作区根、绝对路径、`file://`）
- 存盘链：Ctrl+S、空闲自动保存、外部变更守卫

### 终端

- libghostty-vt 终端引擎（Rust 后端）+ Rune 原生帧解码与彩色单元格渲染，多会话 PTY
- 一个终端标签内多窗格，均分 / 自由布局，比例与像素拖拽
- 布局与标注持久化

### 内置浏览器

- 桌面端 CEF 158.1.0 OSR 引擎（`adlo/browser-engine`），Web 端 iframe 受限降级
- 标签、书签、历史、下载
- 站点元数据缓存

### Git

- 变更查看、补丁预览 / 应用 / 回滚
- 快照与 worktree 切换

### 系统与存储

- 剪贴板历史、系统监视器、系统凭据存储
- 统一数据根，设置 → 存储展示当前数据根
- 目前仅支持中英两种语言与亮 / 暗主题

## 下载与安装

- 系统要求：Windows x64
- 安装包：NSIS（.exe），已签名；SHA-256 校验和随 Release 提供
- 应用数据根：由 `adl-server --data-dir` 与 `storage-locator.json` 解析，设置 → 存储可查看当前路径
- 首次启动会进行环境准备（Node / Git / Bash / CEF / DSH / OpenCode），需要网络连接，可在设置中配置镜像源

暂不支持 Linux 与 macOS。

## 快速开始（开发）

环境要求：Node.js 24.15+、pnpm 12.x+、Rust 1.85+

| 模式 | 命令（在 `adlo/` 执行） | 说明 |
| --- | --- | --- |
| Rune 桌面 | `pnpm run dev` | 启动隔离 `adl-server` 并运行 Rune 桌面壳 |
| Rune 浏览器预览 | `pnpm run dev:web` | wasm32 预览 + 隔离 `adl-server`（需 `wasm32-unknown-unknown` 目标与匹配的 `wasm-bindgen-cli`） |
| 双端同时 | `pnpm run dev:both` | 同一隔离后端同时启动桌面与浏览器预览；各工作树/每次运行的数据、端口、日志互相隔离 |
| 发布构建 | `pnpm run build` | 暂存 release 版服务端、Rune 壳与辅助进程 |
| 安装包 | `pnpm run rune:package:release && pnpm run rune:nsis -- --package rune-app/package --build` | 暂存发布包并构建 NSIS 安装包（不带 `--build` 只生成 `.nsi` 脚本） |

## 技术栈

| 层级 | 技术 |
| --- | --- |
| 桌面壳 | Rune（Rust 原生，桌面/Web 同源） |
| 后端 | Rust + tokio + rusqlite + adl-server |
| 界面 | Rune 组件与 `adl-server` HTTP/WS 契约 |

## 仓库结构

| 目录 | 职责 |
| --- | --- |
| [adlo/](./adlo/) | 实现工作区：Rust + Rune 桌面/Web 壳与 `adl-server` 后端 |
| [docs/](./docs/) | 架构设计、开发约束、知识库 |
| [docs/analysis/adlo/](./docs/analysis/adlo/) | Adlo 源码地图（渐进式索引） |
| `references/` | 外部参考源码（需本地拉取，默认不入库） |

## 文档

- [AGENTS.md](./AGENTS.md) — 项目治理与编码规范
- [CONTRIBUTING.md](./CONTRIBUTING.md) — 贡献指南
- [GLOSSARY.md](./GLOSSARY.md) — 领域术语表
- [CONTEXT.md](./CONTEXT.md) — 架构与实现说明
- [adlo/README.md](./adlo/README.md) — 实现工作区快速开始
- [docs/knowledge-base/README.md](./docs/knowledge-base/README.md) — 经验教训索引

## 许可

[MIT](./LICENSE) © 2026 K-irito02
