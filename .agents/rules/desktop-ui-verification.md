---
description: Rune 桌面/Web 界面验证流程——无头场景、真实窗口与视觉验收边界
globs: adlo/rune-app/**
alwaysApply: false
---

# 桌面端 UI 验证

## 核心规则

修改 Rune 壳界面或主题后，必须重新运行应用验证效果。**主观 UI/UX 验收由用户完成**；自动化只做结构/状态/无头场景证据，不能替代真实窗口的视觉确认。

## 适用范围

| 路径 | 说明 |
| --- | --- |
| `adlo/rune-app/src/**` | Rune 状态、组件、主题、i18n 与无头场景 |
| `adlo/rune-app/i18n/catalog.json` | 中英词表（改后重新生成 `i18n_catalog.rs`） |
| `adlo/rune-app/src/theme.rs` | 亮/暗语义 token |

## 验证流程

1. 修改 UI 代码/词表/主题 token。
2. 运行 `pnpm --dir adlo run check:fast`、`cargo test -p adlo-rune --lib`。
3. 运行无头场景核对结构与状态：`pnpm --dir adlo run e2e:rune`（7 个场景），或单个 `cargo run -p adlo-rune -- --scene <scene> --tree <json> --settle`；需要快照时加 `--snap <png>`。
4. 启动真实桌面实例（`pnpm --dir adlo run dev`，由用户查看窗口）确认视觉效果与交互；**双端验证**：浏览器预览用 `pnpm --dir adlo run dev:web`（或 `dev:both` 同时开两端，各自隔离数据根/端口/日志），并用 wasm32 编译检查与真实 `adl-server` 的降级路径验证；桌面专属能力按 [dual/layer rules](../../docs/architecture/current/system-overview.md) 明确提示不可用。
5. 把场景/命令与结论记入进度文件；自动化通过 ≠ 视觉验收通过。

## 有效证据边界

- **无头树**证明渲染树非空与关键节点/文案存在，不证明真实字体、像素级对比度、鼠标命中或动画帧率。
- **日志与端点**证明服务端状态、错误路径与数据根落点；Rune 原生窗口没有 DOM/CSS 计算样式可读，不要套用旧 `ui-probe`/WebView2 CDP 流程。
- **CEF 浏览器页面**可用引擎 `--cef-smoke`、`browser.rs` 解析测试与浏览器数据文件取证；页面交互问题按站点在真实桌面窗口中复现。
- 主题 token 改动核对亮/暗两套 `Theme` 语义值与无头快照；主观观感由用户确认。

### 可选自动化冒烟

Rune 壳/启动流程改动可先跑 `pnpm run e2e:rune`（见 [commands.md](./commands.md) 与技能 `desktop-e2e-wdio`）。**自动化通过 ≠ 视觉验收通过**：仍须在真实窗口内由用户确认。

## 验证手段排障

- **无头场景为空/退出非零**：检查 `adlo-rune` 构建是否成功、`--tree` 输出路径是否可写；`e2e:rune` 失败信息会包含 scene 与 stderr。
- **真实窗口连不上后端**：确认 `pnpm run dev` 输出了 `[rune-dev] server=http://127.0.0.1:<port>`，且 `adl-server` 进程仍存活；浏览器预览确认 `[rune-dev] web=` 与 `[rune-dev] logs=`，并检查该日志目录；直接 `cargo run -p adlo-rune` 需要自行设置 `ADL_SERVER_URL` / `ADL_SERVER_PORT`。
- **界面文案缺失/乱码**：先跑 `gen-rune-i18n --check` 与 `check-rune-i18n`，再核对 `State.lang` 与动态数据是否误走翻译入口。
- **桌面专属功能（CEF/PDF/媒体会话/文件对话框）**：在 Web 端应显示明确降级提示；桌面端按 `adlo/rune-app/README.md` 的辅助进程/本地 socket 说明排障。
- 涉及系统代理/首次环境准备时，可先在设置中查看 `/env/status` 与诊断报告；不要用旧 `dev:preview` 的 `VITE_ADL_SKIP_FIRST_RUN`（已不存在）。

## 相关

- [quality-gates.md](./quality-gates.md) — 门禁与测试命令
- [commands.md](./commands.md) — 常用命令
- 技能 `desktop-e2e-wdio`（Rune 无头 E2E 入口）
