# Adlo 目录、模块与依赖约定

> 目标：让 Agent 无需猜测新代码该放哪。每个目录职责唯一、入口唯一、依赖方向可检查。术语以 [GLOSSARY.md](../GLOSSARY.md) 为准。

## 1. 仓库根

```text
slot-1/
  AGENTS.md          # Agent 导航地图（只做索引与硬规则）
  README.md          # 项目简介
  LICENSE
  .gitignore / .editorconfig / .gitattributes
  adlo/              # 唯一实现 workspace（含 docs/）
  references/        # 上游参考仓库（本地，只读参考）
```

根目录不恢复旧 `docs/`、旧治理用 `.agents/`、`.opencode/`、`.husky/`、旧 `scripts/` 等；`.agents/skills/` 与 `.skill-lock.json` 仅作为本机第三方技能工具产物，已被忽略、不入库。本工作树已安装 Rune 官方 `rune` 技能到 `.agents/skills/rune/SKILL.md`（来源 anomalyco/rune 的 `skills/rune`，lock 记录位于 `.agents/.skill-lock.json`），仅本机使用、不提交；React→Rune 迁移与官方组件审计见 [research/rune-react-migration.md](../research/rune-react-migration.md)，大型组件与旧版对齐分工见 [ADR 0013](../adr/0013-official-components-and-legacy-ui.md)。新规则与文档只写 `adlo/docs/` 与模块 `README.md`。

## 2. 后端 workspace（`adlo/crates/`）

| crate | 职责 | 禁止 |
| --- | --- | --- |
| `adlo-protocol` | HTTP/WS 路径、DTO、事件、错误码、协议版本、可生成 schema | 业务逻辑、IO、依赖其它 adlo crate |
| `adlo-domain` | 领域模型、不变量、纯用例；按域模块（workspace/editor/terminal/browser/settings/environment/...） | 直接 fs/net/process/sqlite、依赖 adapters/server/UI |
| `adlo-adapters` | 实现 domain 端口：SQLite、fs、git、pty、cef、进程、系统能力、http 客户端；含 terminal 输入编码、browser 运行时监督器、download_source、harness_version、update/default_browser/port_scan | 业务规则、HTTP 路由 |
| `adlo-plugin` | 插件内核：manifest/id/能力校验、SQLite 注册表与生命周期、配额存储、内容脚本判定、资产安全/CSP（不依赖 server/UI/Tauri） | Tauri/WebView2、直接 HTTP 路由 |
| `browser-engine` | 独立 CEF OSR 引擎进程（默认 feature 不依赖 CEF，`cef` feature 可选；`adlo-browser-engine` 二进制、socket wire 协议、帧/下载/扩展） | 依赖 `adlo-server`/`adlo-rune`；默认构建下载 CEF |
| `adlo-server` | 薄进程：配置、依赖装配、路由、WS、认证、日志、生命周期 | 领域规则、直接 SQL（应经 adapters） |

依赖方向：`server → adapters → domain`、`server → protocol`、`server → adlo-plugin`、`adapters → protocol`、`domain → protocol`（只在需要共享类型时；否则 domain 自持模型）、`protocol` 无内部依赖；`browser-engine` 为独立进程，不依赖其它 `adlo` crate。

**域模块约定（`adlo-domain/src/<domain>/`）**：

- `model.rs`：实体、值对象、不变量
- `usecase.rs` 或 `service.rs`：纯用例函数（接收端口 trait 或数据）
- `ports.rs`：该域需要的外部能力 trait（由 adapters 实现）
- `mod.rs`：仅重导出与模块说明
- 域内测试与实现同文件 `#[cfg(test)]` 或 `tests.rs`；域间共享类型放 `adlo-domain/src/shared/`，不跨域直接引用私有模块

## 3. Rune UI 模块（`adlo/rune-app/src/`）

```text
src/
  main.rs                 # 启动入口，仅装配 App
  app/                    # 应用顶层：AppState、Action/Update、Effect、全局命令、生命周期
  shell/                  # 壳区域：titlebar、left_sidebar、center、right_panel、overlays
  design/                 # Adlo tokens/theme/typography/motion/breakpoints（Kit + KitExt）
  kit/                    # Adlo 公共组件 facade（包装 rune-kit 与自有基础组件）
  features/
    settings/             # 每域固定子文件：mod.rs / model.rs / state.rs / ops.rs / view.rs（或 view/）
    environment/
    workspace/
    editor/
    terminal/
    browser/
    ...
  platform/               # 桌面/Web/移动能力端口与适配（窗口/对话框/文件选择/CEF/媒体...）
  transport/              # adlo-server HTTP/WS 客户端、与 adlo-protocol 对接、错误映射
  i18n/                   # 词表加载与语言辅助（key 化）
  assets/                 # 内嵌图标/字体/资源
```

**每个 module 目录必须有 `README.md` 或 `mod.rs` 顶部 `//!` 说明**：职责、入口接口、不做什么、允许依赖、测试命令。

**UI 依赖方向**：

- `app` 可依赖 `shell`、`features`、`design`、`kit`、`platform`、`transport`、`i18n`、`assets`
- `shell` 可依赖 `features`、`kit`、`design`、`platform`、`transport`、`i18n`、`assets`
- `features/<domain>` 可依赖 `kit`、`design`、`platform`、`transport`、`i18n`、`assets`；禁止依赖其它 `features/<other>`
- `kit` 可依赖 `design`；不依赖 `transport`、`platform` 与 `features`
- `design` 无业务依赖
- `platform` 不依赖 `features`、`shell`
- `transport` 不依赖 `features`、`design`、`kit`

**跨域协作**：通过 `app` 的 Action / Effect / 事件总线，或共享端口（如 `platform::FilePicker`）与稳定数据模型；不直接 import 别的 feature 模块。

## 4. 文件与代码约定

- 新文件非测试代码不超过 800 行；超过即按职责拆子模块（`view/`、`ops/`）。
- 文件名即职责：`model.rs`（数据与解析）、`state.rs`（状态与纯更新）、`ops.rs`（effects 与命令）、`view.rs`（Rune 视图）；禁止把 I/O、解析、渲染混在一个文件。
- 所有新标识符、包、二进制、环境变量与协议使用 `adlo` / `ADLO_` 前缀；新代码禁止出现 `adl` 前缀。
- 公开接口写 Rust doc；模块与目录说明写在就近 `README.md` 或 `//!`。
- 文案使用 i18n key；动态用户数据包装为不翻译文本；颜色、间距、字体只消费 `design` token，不写魔法值。
- 测试：领域纯函数同模块 `#[cfg(test)]`；Rune 集成测试放 `rune-app/src/tests/{support,terminal,...}`（`lib.rs` 只保留 `#[cfg(test)] mod tests;`），场景 fixture 留在 `app/scenes*`，测试专用 helper 放 `src/tests/support`；适配器集成测试用临时目录或临时数据库。
- 脚本：`scripts/lib/scenes.mjs` + `scripts/scenes/*.mjs` 是 36 场景/82 golden 的唯一清单（`golden.mjs`/`scene-smoke.mjs` 派生，支持 `--jobs/--only/--domain/--list`）；`scripts/live.mjs` + `scripts/live/*.json` 是可复用真实服务 live 证据 runner（隔离 data/workspace、临时端口、截图/树/ui-state/sessions 与断言）；`check.mjs --fast` 仅 fmt+clippy+`adlo-rune --lib`，默认全量门禁不变。
- 所有新 HTTP/WS 契约同时更新 `adlo-protocol`、服务端路由、客户端 transport 与契约测试。

## 5. 验证入口（新脚本建立后）

| 目的 | 命令或入口 |
| --- | --- |
| 编译检查 | `cargo check -p adlo-protocol -p adlo-domain -p adlo-adapters -p adlo-server -p adlo-rune` |
| 后端纯测 | `cargo test -p adlo-domain -p adlo-adapters -p adlo-server` |
| UI 测试 | `cargo test -p adlo-rune --lib` |
| 格式与 lint | `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings` |
| 无头场景 | `cargo run -p adlo-rune -- --scene <scene> --tree <json> --snap <png>` |
| 视觉对比 | `node adlo/scripts/visual-parity.mjs`（旧 Oracle 与新版截图加差异报告） |
