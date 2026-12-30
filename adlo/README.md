# Adlo 实现工作区（Rust + Rune）

该工作区托管 `Adlo` 桌面应用的 **Rust + Rune** 实现：Rune 桌面/Web 同源壳、`adl-server` 后端、CEF OSR 浏览器引擎与 Rust 业务 crate。

## 快速开始

```powershell
# 依赖（在仓库根先装 git 钩子，再在 adlo 工作区装工具链）
pnpm install
pnpm --dir adlo install

# 桌面开发（于 adlo/ 执行）：构建并启动隔离 adl-server，再运行 adlo-rune
pnpm run dev            # 等价于 pnpm run dev:rune
pnpm run dev:web        # 浏览器预览（wasm32 + 隔离 adl-server，需要 wasm32 目标与匹配的 wasm-bindgen-cli）
pnpm run dev:both       # 桌面 + 浏览器预览同时启动（同一隔离后端，各自随机端口）
# 日志参数示例：--log-level debug --log-mode multi --log-dir <dir> --keep-logs
```

`pnpm run dev` / `dev:web` / `dev:both` 均由 `scripts/run-rune-surface.mjs` 启动：每次运行在系统临时目录创建隔离数据根、`ADL_STORAGE_LOCATOR_PATH`、独立 `adl-server` / 预览端口与日志目录，并按工作树派生 `ADL_INSTANCE_ID`；启动后打印 `[rune-dev] mode=/instance=/data=/logs=/server=`（`dev:web`/`dev:both` 另有 `web=`），退出时清理（`--keep-logs` 保留、`--log-dir` 覆盖日志落点）。浏览器预览与桌面共用 `rune-app/src/` 源码，预览服务把本次 server URL 注入 `window.__ADL_SERVER_URL__`；`cargo check -p adlo-rune --target wasm32-unknown-unknown` 仍可用于编译检查。

## 目录结构

```
adlo/
├── Cargo.toml          # Rust workspace 根
├── crates/             # Rust 业务 crate（server / kernel / workspace / pty / browser / env …）
├── rune-app/           # Rune 壳：同一份源码面向桌面与 wasm32，含无头场景与 i18n 词表
├── browser-engine/     # CEF 158.1.0 OSR sidecar（本地 socket 线协议）
├── packages/           # 内嵌插件（builtin-plugins）与 plugin-sdk
├── resources/          # 环境基线、CEF 必需文件清单与 runbooks（7 份）
├── public/             # 设计规范等静态资料
└── scripts/            # 门禁、打包、发布、审查与工作树工具
```

> 设计与治理文档位于仓库根 `docs/`（architecture / design-system / analysis），本工作区内无 `docs/` 目录。

## 关键文档

| 文档 | 内容 |
| --- | --- |
| [AGENTS.md](./AGENTS.md) | 实现工作区治理：技术栈、安全边界、调试与门禁 |
| [CONTRIBUTING.md](./CONTRIBUTING.md) | 必跑检查、Rune 打包/安装器同步项、`adl-server` 端点清单 |
| [rune-app/README.md](./rune-app/README.md) | Rune 壳能力现状、无头场景与调试参数 |
| [browser-engine/README.md](./browser-engine/README.md) | CEF 引擎能力、构建前置与产物校验 |
| [仓库根 AGENTS.md](../AGENTS.md) | 项目治理规则、双根结构、禁止项、真源定位 |
| [docs/analysis/adlo/](../docs/analysis/adlo/) | ADL 源码地图 — 本项目的渐进式索引 |
| [docs/architecture/](../docs/architecture/) | 系统架构、技术栈、国际化、主题 |
| [docs/design-system/](../docs/design-system/) | 设计 Token、主题、组件、可访问性 |

## 测试与门禁

```powershell
pnpm run check:fast          # 注释断言、Rune i18n、死代码、vendored 校验、脚本 lint 等快检
pnpm run check:repo          # 仓库不变量聚合（pre-push 共用）
pnpm run test:scripts        # 脚本单测
cargo test --workspace       # Rust 全量测试
cargo test -p adl-server     # 仅测试指定 crate
```

Rune 桌面 E2E（opt-in，不进 `check:all`）：

```powershell
pnpm run e2e:rune    # 构建 adlo-rune 后运行 7 个无头场景并校验 --tree 渲染树
```

详见 [AGENTS.md](./AGENTS.md)、[CONTRIBUTING.md](./CONTRIBUTING.md) 与技能 `desktop-e2e-wdio`。

## 技术栈

| 层 | 选型 |
| --- | --- |
| 桌面/Web 壳 | Rune（Rust 原生，桌面与 wasm32 同源） |
| 后端 | Rust + tokio + rusqlite + `adl-server` HTTP/WS |
| 浏览器 | 桌面 CEF 158.1.0 OSR sidecar，Web 端 iframe 受限降级 |
| 终端 | libghostty-vt（`crates/ghostty-vt` / `crates/pty`）+ Rune 原生帧渲染 |
| 打包 | Rune 独立打包链（`rune:package[:release]` / `rune:nsis` / `rune:release`） |

完整技术栈与已实现功能清单见 [system-overview.md](../docs/architecture/current/system-overview.md)（AGENTS.md 只保留边界与约束，不复制清单）。
