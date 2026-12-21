# Adlo · 阿洛

中文 | [English](./README.en.md)

把工作区、编辑器、终端与内置浏览器收进同一个窗口的桌面应用。

GitHub：[发布页](https://github.com/K-irito02/Adlo/releases/latest) · [问题反馈](https://github.com/K-irito02/Adlo/issues)  
Gitee：[发布页](https://gitee.com/K_irito/Adlo/releases) · [问题反馈](https://gitee.com/K_irito/Adlo/issues)

![Adlo 主界面](./docs/assets/screenshots/main-zh-CN.png)

## 它是什么

Adlo · 阿洛 是基于 Rust + Tauri 2.x 构建的桌面应用。打开一个工作区后，可以在同一界面里查看文件树、编辑代码、运行终端命令、浏览网页，并审阅 Git 变更。

## 主要能力

### 工作区与编辑器

- 多工作区管理、文件树、大纲解析
- 文件检索：分页结果窗口、忽略规则、按工作区绑定
- CodeMirror 编辑器、文件预览、差异查看（inline / side-by-side）
- Markdown 预览内嵌图片 / 音频 / 视频 / PDF（相对路径、工作区根、绝对路径、`file://`）
- 存盘链：Ctrl+S、空闲自动保存、外部变更守卫

### 终端

- libghostty-vt 终端引擎（Rust 后端）+ 自建 WebGL2/Canvas2D 渲染器，多会话 PTY
- 一个终端标签内多窗格，均分 / 自由布局，比例与像素拖拽
- 布局与标注持久化

### 内置浏览器

- WebView / iframe 双模式
- 标签、书签、历史、下载
- 站点元数据缓存

### Git

- 变更查看、补丁预览 / 应用 / 回滚
- 快照与 worktree 切换

### 系统与存储

- 剪贴板历史、系统监视器、系统凭据存储
- 统一数据根、启动期迁移、设置面板存储组
- 目前仅支持中英两种语言与亮 / 暗主题

## 下载与安装

- 系统要求：Windows x64
- 安装包：NSIS（.exe），已签名；SHA-256 校验和随 Release 提供
- 应用数据目录：`%APPDATA%\com.adlo.app`
- 首次启动会进行环境准备（Node / Git / Bash 等依赖检测），需要网络连接，可在设置中配置镜像源

暂不支持 Linux 与 macOS。

## 快速开始（开发）

环境要求：Node.js 24.15+、pnpm 12.x+、Rust 1.85+

| 模式 | 命令（在 `adlo/` 执行） | 说明 |
| --- | --- | --- |
| Tauri 桌面 | `pnpm run dev:tauri` | 生产级桌面应用 |
| 浏览器预览 | `pnpm run dev:browser` | 快速开发迭代 |
| 双端同时 | `pnpm run dev:both` | Tauri 桌面 + 浏览器 Vite 页（真实双端验证用 `dev:tauri` + `dev:preview`） |

## 技术栈

| 层级 | 技术 |
| --- | --- |
| 桌面框架 | Tauri 2.x |
| 后端 | Rust + tokio + rusqlite |
| 前端 | React 19 + Vite + Zustand + TypeScript |

## 仓库结构

| 目录 | 职责 |
| --- | --- |
| [adlo/](./adlo/) | 实现工作区：Rust + Tauri 2.x 桌面应用 |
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
