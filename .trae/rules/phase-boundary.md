---
description: Project shape and scope boundaries
alwaysApply: true
---

# 项目形态与范围边界

## 已实现范围

- 架构底座：Rust + Rune 桌面/Web 同源壳、`adl-server` HTTP/WS、SQLite 持久化、CEF OSR 浏览器引擎、安全边界（本地回环 + 类型化端点 + CEF 站点规则）
- 工作区：多工作区管理、文件树、大纲解析、搜索、Git 可视化、补丁预览/应用/回滚、快照
- 终端：libghostty-vt 终端引擎 + Rune 原生帧渲染 + 多窗格布局（均分/自由、四向分屏、恢复自动布局、自定义布局卡片）；详见 [terminal.md](../../docs/architecture/current/terminal.md)
- 编辑器：Rune 多标签 `TextEdit` + 文件预览 + 差异查看（inline/side-by-side）
- 内置浏览器：桌面 CEF OSR / Web iframe 降级、标签/书签/历史/下载、站点元数据缓存、扩展（CRX3）
- harness 宿主集成：进程托管、内嵌与系统版本管理、下载源/镜像配置
- 环境依赖：node / git / bash / cef / webview2 / adlserver / netprobe 的检测、安装、诊断与 runbooks
- 存储治理：统一数据根、设置 → 存储、服务端启动期迁移
- 系统能力：剪贴板历史、系统监视器、CI 状态、凭据存储、i18n 国际化、应用更新

功能清单真源见 [docs/architecture/current/system-overview.md](../../docs/architecture/current/system-overview.md)。

## 受控变更（须遵循对应规则）

| 变更类型         | 必须遵循              |
| ---------------- | --------------------- |
| Rust 后端模式    | `rust-patterns.md`、`rust-server-handler-recipe-pattern.md` |
| Rune UI/状态     | `dev-rules.md`、`design-system.md`、`error-handling.md` |
| CEF 浏览器引擎   | [browser-engine/README.md](../../adlo/browser-engine/README.md) 与 ADR 0072/0073 |

## 新功能评估

引入新功能前必须确认：

- [ ] 是否在已实现范围内（见上文）？
- [ ] 是否需要新增 HTTP/WS 端点 / CEF 线协议消息 / Rune 状态模块？
- [ ] 是否涉及 Rune 客户端直接访问系统资源（禁止）或需明确 Web 降级？
- [ ] 是否需要新增持久化存储或数据根文件？
- [ ] 是否需要同步文档、术语表与 ADR？

## 相关文件

- [AGENTS.md](../../AGENTS.md)
