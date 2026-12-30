# 功能对等账本（Feature Ledger）

> 旧版 Oracle：`main` / `slot-2` 的 Tauri + React 桌面（只读）。新设计允许视觉差异；**功能与工作流等价**是硬门槛。
> 状态：`待开始` → `进行中` → `部分` → `接近` → `对等（已验证）`；未给出验证证据不得标「对等」。
> 对应规格与工单：M0 见 [m0-foundation/spec.md](../features/m0-foundation/spec.md) 与 `issues/`，M1 见 [m1-shell-settings-environment/spec.md](../features/m1-shell-settings-environment/spec.md) 与 `issues/`。

## M0/M1 范围

| ID | 能力 | 旧版 Oracle 参考 | 新落点（计划） | 状态 | 验证 / 备注 |
| --- | --- | --- | --- | --- | --- |
| F-01 | 壳布局与区域划分 | `frontend/src/app/regions/*`、`styles/regions/*` | `rune-app/src/shell/*`（M1 框架态） | 待开始 | M1 细线框架 + 区域 key/截图 |
| F-02 | 设置导航框架（12 组） | `frontend/src/app/components/settings/*` | `rune-app/src/features/settings` | 待开始 | M1 12 组导航 + 占位 |
| F-03 | 设置 · General（主题/语言/偏好） | `settings` / `/app/preferences` | `adlo-domain/settings` + `features/settings/view` | 待开始 | 亮暗/中英/持久化/重置测试 |
| F-04 | 设置 · Environment（依赖状态/来源/安装） | `features/environment/*`、`crates/adl-env` | `adlo-domain/environment` + `adlo-adapters` + `features/environment` | 待开始 | 六依赖：node/git/bash/cef/dsh/opencode；WebView2 移除 |
| F-05 | CEF 来源选择（auto/system/host/custom） | 旧版仅 host；参考 `env` 来源解析 | `adlo-domain/environment` + `features/environment` | 待开始 | 系统探测/校验/未安装态/不静默回退测试 |
| F-06 | 首启环境向导（6 项顺序/重试/进度） | `features/environment/FirstRunProvisioningWizard` | `features/environment` + `trajectory` | 待开始 | 与设置页共用后端状态；无网/失败/重试场景 |
| F-07 | WebView2 彻底移除 | 旧 `webview2` 环境项 | 新协议/域/UI/基线均无 | 待开始 | 断言协议/树/设置无 webview2 |
| F-08 | 健康检查 / 应用信息 / WebSocket 事件 | `adl-server` health/env routes | `adlo-protocol` + `adlo-server` | 待开始 | 契约测试/真实服务 |
| F-09 | 验证基座（无头场景/组件画廊/视觉差分/账本） | 旧 Vitest/设计系统 | `adlo/scripts` + `rune-app` scenes | 待开始 | M0 验收 |

## 后续领域（按切片推进）

| ID | 能力 | 旧版 Oracle 参考 | 新落点（计划） | 状态 |
| --- | --- | --- | --- | --- |
| F-10 | 工作区 / 多工作区 / 文件树 | `features/file-tree`、`multi-workspace` 等 | `adlo-domain/workspace` + `features/workspace` | 待开始 |
| F-11 | 文件操作 / 搜索 / 大纲 | `workspace/*` | 同上 | 待开始 |
| F-12 | 编辑器（多标签/高亮/折叠/查找/保存冲突） | `features/editor` | `features/editor` | 待开始 |
| F-13 | Diff / 补丁审查 / 预览（Markdown/PDF/Office/媒体） | `diff-viewer`、`patch-review`、`preview` | `features/editor` + `features/preview` | 待开始 |
| F-14 | 终端（多标签/分屏/壳/搜索/WSL/会话恢复） | `features/terminal` | `adlo-domain/terminal` + `features/terminal` | 待开始 |
| F-15 | 浏览器（CEF OSR/标签/下载/书签/历史/站点规则/CDP） | `features/browser` | `adlo-domain/browser` + `features/browser` | 待开始 |
| F-16 | Harness（DSH/OpenCode 版本管理与运行态） | `features/{harness,dsh,opencode}` | `adlo-domain/harness` + `features/harness` | 待开始 |
| F-17 | 插件系统与面板 | `features/plugins`、`packages/plugin-sdk` | `adlo-domain/plugin` + `features/plugins` | 待开始 |
| F-18 | Git 可视化 | `features/git-visualization` | `adlo-domain/gitvis` + `features/gitvis` | 待开始 |
| F-19 | 剪贴板历史与查看器 | `features/clipboard-history` | `adlo-domain/clipboard` + `features/clipboard` | 待开始 |
| F-20 | 系统监控 | `features/system-monitor` | `adlo-domain/sysmon` + `features/sysmon` | 待开始 |
| F-21 | 关于 / 更新 / 通知 / 开屏 | `features/about`、`components/StartupOverlay` | `features/about` / `features/update` | 待开始 |
| F-22 | 桌面原生能力（对话框/剪贴板/媒体会话/单实例/更新） | `src-tauri/src/*` | `adlo-adapters` + `rune-app/platform` | 待开始 |
| F-23 | Web/wasm 双端与移动端远程连接 | `preview-bridge`、`rune-app` wasm | `transport` + `platform` + `features` | 待开始 |

## 视觉差分记录（新设计允许）

- 每个 M1/M2 界面场景生成 `old`（旧 Oracle）与 `new`（新 Rune 截图）并排/差异报告，默认仅记录不阻断；有意视觉变化在此登记场景与原因。
