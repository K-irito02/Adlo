---
name: desktop-e2e-wdio
description: Rune 桌面端无头 E2E 冒烟（e2e:rune）：构建 adlo-rune 后逐一运行 shell/ready/wizard/workspace/terminal/browser/error 场景并校验 --tree 渲染树非空；用于 Rune 界面/启动流程改动回归、排查无头场景失败，或确认桌面壳仍可渲染。旧的 @wdio/tauri-service / adlo/e2e 已随 Tauri 移除。桌面 UI 仍由用户做真实窗口验收。
---

# Rune 桌面无头 E2E（e2e:rune）

> 入口：`adlo/scripts/e2e-rune.mjs`（`pnpm --dir adlo run e2e:rune`）
> 旧 Tauri WebDriver 套件（`adlo/e2e/`、`e2e:build`、`e2e`）与 `@wdio/tauri-service` 已删除；不要引用旧命令或配置。

## 1. 先判断该不该用

| 你在做什么 | 用什么 |
| --- | --- |
| Rune 壳/启动流程/主题/i18n/面板结构回归 | **本技能**：`pnpm --dir adlo run e2e:rune` |
| Rune 状态、组件、模型逻辑 | `cargo test -p adlo-rune --lib` |
| 服务端端点/业务 | `cargo test -p <crate>` / `pnpm --dir adlo run test:scripts` |
| 桌面专属能力（CEF/PDF/媒体/对话框） | 无头场景 + 真实日志；视觉/交互由用户按编号步骤验收 |
| 真实窗口视觉验收 | 用户手动操作（本套件不替代） |

**不要**把它当默认门禁：每轮会构建 `adlo-rune` 二进制并启动 7 个无头场景。它**不进** `check:all`，也不替代人工视觉验收（见 `desktop-ui-verification.md`）。

## 2. 快速开始

在 `adlo/` 下执行：

```powershell
pnpm run e2e:rune                 # 构建 adlo-rune 后跑全部 7 个场景
pnpm run e2e:rune -- --skip-build # 复用 target/debug/adlo-rune.exe（或 ADLO_RUNE_BIN）
```

场景固定为 `shell`、`ready`、`wizard`、`workspace`、`terminal`、`browser`、`error`；每个场景运行 `adlo-rune --scene <scene> --tree <tmp>/tree-<scene>.json`，要求退出码 0 且输出的渲染树 JSON 为非空对象。成功输出形如：

```text
[e2e:rune] scene=shell OK bytes=<n>
...
```

**成功判定**：退出码 0，7 行 `scene=... OK` 全部出现；无残留 `adlo-rune` / `adl-server` 进程。

## 3. 它是怎么跑起来的

| 层 | 位置 | 作用与约束 |
| --- | --- | --- |
| 无头入口 | `adlo/rune-app/src/lib.rs` | 解析 `--scene` / `--tree` / `--snap` / `--settle` / 实时脚本参数，渲染树写到 JSON |
| 场景定义 | `adlo/rune-app/src/lib.rs` 的 scene 构造与 fixture | 每个 scene 构造确定性的 `State`/快照；不依赖真实 `adl-server` |
| 构建 | `adlo/scripts/e2e-rune.mjs` | 默认 `cargo build -p adlo-rune --bin adlo-rune`；`ADLO_RUNE_BIN` 可指定自定义二进制 |
| 清理 | `e2e-rune.mjs` | 在系统临时目录创建 `adl-rune-e2e-*` 并 `finally` 删除；不会触碰 dev 数据根或安装版 |

**边界**：无头场景证明渲染树/状态构造成功，不证明真实窗口的字体渲染、鼠标命中、动画帧率、CEF 页面内容或原生辅助进程行为。

## 4. 常用变体

```powershell
# 单个场景直接跑（保留树文件供检查）
cargo run -p adlo-rune -- --scene ready --tree $env:TEMP\rune-tree-ready.json --settle
# 导出快照（需用户/工具可读取 PNG）
cargo run -p adlo-rune -- --scene ready --snap $env:TEMP\rune-ready.png --settle
# 连接真实服务器跑实时脚本（需要先启动 adl-server 并设置 ADL_SERVER_URL）
$env:ADL_SERVER_URL='http://127.0.0.1:<port>'
cargo run -p adlo-rune -- --realtime --script <script.json> --duration 2.5 --tree $env:TEMP\rune-tree.json
```

## 5. 新增/扩展场景

- 场景应自行构造确定性 `State`/快照 fixture，不依赖真实工作区或个人数据根。
- 在 `State` 渲染分支添加稳定节点 key（已有测试依赖 `key(...)` 唯一性）；树断言放在 `cargo test -p adlo-rune --lib` 或 `e2e-rune.mjs` 之后。
- 新增/修改 i18n 词条后重新生成 `i18n_catalog.rs`；无头场景同时受 `check-rune-i18n` 与 `gen-rune-i18n --check` 约束。
- 不把临时树/截图写入仓库；放到 `$env:TEMP` 或 session 临时目录并在 P6 清理。

## 6. 已知坑（症状 → 根因 → 处理）

| 症状 | 根因 | 处理 |
| --- | --- | --- |
| `[e2e:rune] scene=... exited N` | 场景渲染或参数解析失败 | 单独跑该场景看 stderr；检查 `--scene` 拼写与 fixture 是否返回 Err |
| `rendered an empty tree` | 场景状态为空或分支提前返回 | 在 `lib.rs` 对应 scene 构造处检查状态；加稳定 key 后重跑 |
| `missing Rune binary` | 未构建或 `ADLO_RUNE_BIN` 路径错误 | 去掉 `--skip-build` 或修正 `ADLO_RUNE_BIN` |
| `cargo build failed` | Rust 编译错误或二进制被占用 | 先修 `cargo test -p adlo-rune --lib`/`cargo check`；检查残留 `adlo-rune.exe` |
| 构建很慢 | 首次全量编译 workspace 依赖 | 冷工作树预留数分钟；长命令重定向到日志后读 tail |
| 想验证 CEF/系统媒体等桌面专属能力 | 无头场景不启动真实 CEF/辅助进程 | 用 `--cef-smoke`/日志/数据根取证，视觉与交互交用户确认 |

## 7. 排障顺序

1. **确认二进制新鲜**：`cargo build -p adlo-rune --bin adlo-rune`；必要时先清掉占用 `target/debug/adlo-rune.exe` 的旧进程（只结束本工作树实例）。
2. **单场景定位**：`cargo run -p adlo-rune -- --scene <scene> --tree <tmp.json>`；失败时看 stderr 与 JSON 内容。
3. **跑测试基线**：`cargo test -p adlo-rune --lib`；若是模型/状态问题先修单测。
4. **检查日志/数据**：无头场景不需要 `adl-server`；若使用 `--realtime`，先确认 `ADL_SERVER_URL` 与后端存活。
5. **仍失败**：对照当前 `lib.rs` 场景构造与 `e2e-rune.mjs` 逻辑，不要套用旧 WDIO/Tauri 排障。

## 8. 历史（已删除）

旧的 `adlo/e2e/`、`@wdio/tauri-service`、`e2e:build` / `e2e`、`tauri.e2e.conf.json` 与 WebView2 下载探针均已随 Tauri/WebView2 移除。历史配置说明见 [references/wdio-tauri-setup.md](./references/wdio-tauri-setup.md)（仅存档）。

## 9. 相关

- 无头场景入口：`adlo/rune-app/README.md`
- 运行与启动：技能 `run-project-surfaces`、规则 `desktop-ui-verification`
- 日志与取证：`docs/development/logs.md` · `docs/agents/session-evidence.md`
