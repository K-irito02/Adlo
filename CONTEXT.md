# 架构与实现说明

本文档记录 Adlo 的架构概念、实现落点与文件路径。规范用词（术语定义与同义项禁用）见 [GLOSSARY.md](./GLOSSARY.md)；架构决策索引见 [docs/adr/README.md](./docs/adr/README.md)；本文档不重复定义术语。

---

## 架构概念

### 双根结构
项目仓库分为两个根目录：根目录负责规划与治理（文档、规则、配置），`adlo/` 负责实际代码实现（Rust 后端、Rune 桌面/Web 同源壳、CEF 浏览器引擎与 Rust 业务 crate）。

### 桌面壳与内置浏览器（Rune + CEF）
桌面壳为 Rune（`adlo/rune-app`，同一份 Rust 源码面向桌面与 wasm32），不再保留 Tauri/React/WebView2 实现；桌面浏览器为 CEF 158.1.0 OSR sidecar（`adlo/browser-engine`，本地 socket 线协议），CEF 作为环境基础依赖在首启按 `node → git → bash → cef → dsh → opencode` 准备，设置中为只读行。Web 端浏览器保留 iframe/受限降级，CEF 仅桌面。决策见 [ADR 0071](docs/adr/0071-rune-shell-and-immediate-webview2-removal.md)、[ADR 0072](docs/adr/0072-cef-osr-engine-and-adlo-release-chain.md)、[ADR 0073](docs/adr/0073-cef-as-env-base-dependency.md)、[ADR 0074](docs/adr/0074-full-rune-migration-parity-and-milestones.md)，现状与边界见 [内置浏览器](docs/architecture/current/builtin-browser.md)。

### 双端一致性
所有功能必须在 **Rune 桌面应用** 和 **Rune 浏览器模式（wasm32）** 中保持**功能行为一致**。两端共用 `rune-app/src/` 源码，差异只在平台能力（原生辅助进程、CEF 桌面浏览器、文件对话框、PDF 光栅化、系统媒体会话等），通过 `adl-server` HTTP/WS 契约与 `rune-app/src/transport.rs` 客户端隔离；Web 端不支持的桌面能力必须返回明确降级结果，不能伪装成功。新增 HTTP/WS 端点必须同步实现 Rune 客户端与 `adl-server` 路由。

### 主工作树与槽位（Worktree Slot）
**主工作树**指仓库本体 `SourceWorkspace/`（常驻 `main`，只做集成与全量验证）；**槽位**指 `SourceWorkspace-worktrees/slot-N/` 这类长期持有的 git worktree 目录，分支在其中轮换复用。并发会话按 **一分支 = 一工作树 = 一会话** 分配，工作树共享对象库（不重复克隆），并通过仓库外的会话注册表 `.sessions/<session>.json` 声明占用。操作手册见技能 [parallel-branch-development](.agents/skills/parallel-branch-development/SKILL.md)（唯一真源）。

### 检索结果分页窗口（Search Window）
文件面板内容检索的结果数量以窗口 `{ offset, limit }` 分页返回：后端"跳过 offset → 收满 limit → **多探一条**判定 `hasMore`"，`hasMore` 为精确值（"恰好取尽"≠"被截断"）；安全阀 5000 由服务端钳制，调用方无法绕过。常量 200/5000 为服务端与 Rune 客户端共享的契约，两侧钉值测试，见 `.agents/rules/cross-language-constant-contract.md`。UI 侧对应「加载更多」「显示全部」与结果上限说明卡。

---

## 架构模式

### 命名空间投影 (Namespace Projection)
模块通过自己的导出命名空间暴露类型，消费者通过命名空间限定符访问。对应本项目：`crates/types/src/types/`（adl-types）中共享类型的组织方式。

### Global 节点 vs Location 节点
服务生命周期管理策略：
- **Global 节点**：进程级单例，如 Database、Git、全局配置
- **Location 节点**：每工作目录独立实例，如 Config、Permission

对应本项目：进程级单例（`adl-logging` 的 tracing 初始化、SQLite 连接池）vs 工作区级实例（`workspace`、`pty` 提供的工作区级能力）。errors crate 只是错误类型定义，并非服务节点。

### Service + Layer 依赖注入
每个领域模块定义三要素：Service 接口声明（方法签名）、Layer 实现绑定（具体实现注入）、节点定义（依赖关系声明）。对应本项目：Rust 中 `trait` 定义 + `adl-server` 状态注入（`ServerState`）模式。

### Schema 驱动类型系统
使用结构化 Schema 定义公共数据模型作为服务端/客户端契约层：
- 所有公共类型在一个独立层定义（本项目对应 `crates/types/`（adl-types）独立 crate）
- 使用 newtype/branded 类型增强类型安全（如工作区 ID 而非裸 `String`）
- 契约默认只读，运行时可变性显式声明
- 通过 serde 序列化/反序列化确保跨进程 JSON 线契约一致性

---

## 后端概念

### adl-server 端点（HTTP/WS）
Rune 客户端与后端之间的唯一业务通道：`adl-server` 提供本机 HTTP/WS 端点，请求/响应类型以 `serde` 定义，返回 `Result<T, AppError>` 结构化错误。客户端经 `rune-app/src/transport.rs` 调用，不直接触碰系统能力、密钥或 SQLite。

### AppError
统一的错误枚举类型，位于 `crates/errors/`。所有服务端错误都通过此类型传播，禁止使用裸 `String` 错误。

### Kernel
共享常量与存储/配置基础设施 crate（`app_info`、`config`、`config_watcher`、`events`、`storage/`），使用 `serde` 序列化。跨进程公共类型契约在独立 crate `crates/types/`（adl-types），由 Rune 客户端与服务端共享 Rust 类型/JSON 形状。

### EntityTable
`storage` crate 中的宏，用于自动生成 SQLite CRUD 操作代码，减少样板代码。

### Layer (adl-logging crate)
Tracing 日志系统的配置层，支持文件输出和结构化字段。

### Sidecar
`adl-server` 是独立后端子进程：开发启动器 `pnpm run dev`（桌面）/ `dev:web`（浏览器预览）/ `dev:both`（双端）在隔离临时数据根、随机端口与独立日志目录上构建并启动它，再以 `ADL_SERVER_URL` 运行 `adlo-rune`（浏览器预览由预览服务把同一 URL 注入 `window.__ADL_SERVER_URL__`）；也可直接以 `ADL_SERVER_URL` / `ADL_SERVER_PORT` 连接已运行的实例。CEF 浏览器引擎 `adl-browser-engine` 是另一独立 sidecar，经本地 socket 由 Rune 浏览器面板驱动。

### Harness 版本管理 UI
DSH 与 OpenCode CLI 的版本/来源/下载源/运行态由 `crates/harness-version/` 后端与 `rune-app/src/harness.rs` / `harness_ui.rs` 的 Rune 设置组承载：通用卡片逻辑收敛在 Rune 壳内，工具差异由 HTTP 端点（`/dsh/*`、`/opencode/*`）返回；设置搜索锚点由 `settings_ui.rs` 统一索引。具体显隐、来源与运行态规则仍归后端与 `docs/architecture/current/env-dependencies.md` / `GLOSSARY.md`。

### DSH 宿主渲染

dsh 基于 npm 发布，启动方式为 `npx @deepseek-ai/dsh@<version> --profile web --no-open`。在应用中作为**浏览器标签**承载于中心多标签宿主（`location='center'` + `isDsh`）；关闭 dsh 标签即彻底退出 DSH 进程（`dsh.close(false)`），DSH 进程不跨重启保留。DSH 标签只按同源且属于 DSH 应用页的 URL 识别；同端口接口与插件面板页面不视为 DSH 入口，不被复用、移动或随重启/卸载关闭（ADR 0035 修订）。

DSH 手动重启可从设置面板 DSH 组运行状态卡、入口页 DSH 行尾或 3080 本地端口卡片右键菜单发起，三处共用确认框，确认后才调用重启且执行中禁用，不自动新建标签（OpenCode CLI 不提供手动重启，见 ADR 0070）。运行状态只展示真实探测的「运行中 / 未运行」compact 徽章；401 运行态指纹只匹配 DSH 0.2.3+ host gate（`Connect to this Host` + `Enter a login token or link`），2xx 以正文包含 `DeepSeek Harness` 子串判定。

### Harness 版本管理 (Harness Version)
dsh 与 OpenCode CLI 共用的版本内核，位于 `crates/harness-version/`：版本目录、选中/回退/卸载、安装任务、来源解析与目录限量由通用层承担，工具差异集中在 `spec.rs` 的 `HarnessSpec` 描述符（DSH = npm 通道；OpenCode = 平台包 tarball 通道，含 1.x `opencode-ai` 与 2.x `@opencode/cli` 两条包线）。DSH 的运行态（端口/标签/auth）仍在 `crates/server/src/handlers/dsh.rs`。

### OpenCode CLI
以命令行形式运行的 harness。版本安装到 `<harnesses>/opencode/versions/installed/<version>/bin/opencode.exe`（直接下载 npm 平台包，不经 node）；每个版本目录内的 `.adl-package` 记录所属包线（1.x / 2.x 的预发布版本号无法从 major 区分）。版本来源解析为宿主托管时，新建终端会把该 `bin` 目录前置到会话 PATH，并额外注入托管数据库/XDG 变量与 2.x 的 `--standalone` shim（见 ADR-0005、ADR-0010、ADR-0011），不写系统/用户环境变量。WSL 发行版会话无法继承 Windows PATH，宿主托管生效时改由受管 WSL 启动脚本在发行版内前置托管目录并把托管环境变量经 `WSLENV` 传递；包装脚本在发行版内已有原生 Linux `opencode` 时优先执行原生程序，仅找不到时才回退托管 Windows 可执行文件（避免隐藏旧 conhost 接管终端查询与重绘），未生效时不改动发行版 PATH 与用户既有文件（见 ADR-0066、ADR-0068）。

### Harness 获取 (Provisioning)
安装包不预置任何 harness 版本。首启环境准备把 DSH 与 OpenCode CLI 作为任务清单中的两项：本机已有（系统或宿主）直接就绪；否则按下载源拉取最新正式版，无正式版退最新预发布版。失败不阻塞应用，可随时在对应设置组重试。

### Download Source
可配置的下载源系统，位于 `crates/download-source/`。支持 npm 仓库地址、镜像源（如 npmmirror）、代理设置与「自动检测选源」（仅 `source_mode=auto` 时生效，手动选择后不再自动覆盖）。配置文件为 `<data_dir>/config/download-sources.json`。

代理三态 `auto | manual | none`（界面文案：自动检测 / 自定义 / 关闭）：`auto` 在构建 HTTP 客户端前对代理端点做 TCP 预检（5 s 缓存），不可达即静默改用直连，真实状态经 `/dsh/source-status` 的 `proxyEffective` 暴露给设置面板；`manual` 失败如实报 `proxy_unreachable`，不静默绕过。探测（`test_source`）与真实下载共用同一套代理解析与回退决策，失败按 `proxy_unreachable / network / http / unknown` 分类后本地化。版本目录请求启用 reqwest `gzip` 并把超时放宽到 60 s（OpenCode 完整 packument 约 25 MB / 12k 版本，gzip 后约 3.6 MB）。代理解析与 reqwest 同源：同一 scheme 下 `HTTP(S)_PROXY`（非空即胜出，即便不可解析）→ Windows 注册表 `ProxyServer` → `ALL_PROXY`；注册表读取 `HKCU\Software\Microsoft\Windows\CurrentVersion\Internet Settings` 的 `ProxyEnable / ProxyServer / ProxyOverride`（直连名单同步生效）。PAC（`AutoConfigURL`）与 hyper-util 一样不解析，因此「未检测到代理，当前直连」的文案成立。两项决策记录见 [ADR-0006](./docs/adr/0006-proxy-auto-silent-direct-fallback.md)（自动回退/手动不回的取舍）与 [ADR-0007](./docs/adr/0007-auto-preference-vs-resolved-source.md)（下拉显示偏好、解析与可用性分列）。

### 环境依赖 (Env Dependency)
应用运行所需的依赖：`node`、`git`、`bash`、`cef`、`webview2`、`adlserver`，以及 `netprobe` 探测项。由 `crates/adl-env/` 的 provider 检测/安装，状态经 adl-server 的 `GET /env/status` 暴露（`EnvStatus`：依赖状态 + 任务快照 + `dataDir` + 默认下载提示）。CEF 仅宿主托管（无系统源/自定义路径），设置中只读并保留刷新/诊断/runbook。`webview2` 作为系统依赖保留检测（WebView 已移除，其检测/诊断行与 runbook 仍在环境组）。

宿主副本与用户指定路径的**可用性**不只看状态：adl-server 启动、install/uninstall 成功、来源切换、设置指定路径时，会把对应目录做**依赖目录注入**（`adl-env::path_env::path_dirs` + `server::env_path`，ADR-0012），新终端、dsh 宿主拉起与内部 git 子进程因此真正使用该版本；既有 PTY 不回溯。`auto` 宿主优先、其次指定路径，`system/custom` 不静默回退到宿主（ADR-0007）。就绪计数与诊断单只统计可检测项；模型凭据是引导项，不参与计数。Node/Git 安装前会对候选下载源并发做 128 KiB Range 探测并按耗时排序，安装下载流式上报字节进度（无 `Content-Length` 仍推进 `done`），暂存成功后才切到落位阶段（ADR-0063）。

### 宿主托管 (Host Source)
依赖的一种来源类型：由应用自己下载并安装到数据目录的副本（区别于系统已安装版本）。实际来源由 `auto`（宿主优先）/`system`/`host` 三种偏好解析，强制来源缺失时返回 `none` 而不静默降级。宿主版本由 `crates/adl-hosted/` 托管。

### env-baseline.json
环境依赖的最低/稳定版本基线资源（`adlo/resources/env-baseline.json`，随包发布）。记录 node stable 与 dist 源、git stable/tag/asset/base、webview2 minimum、cef 版本/引擎修订/cef_build/来源与信任规则，以及 node/git 各自资产的 `sha256` 钉死哈希（安装前完整性校验；钉死版本不可被镜像替换）；用于判定 `meetsBaseline` 与安装版本。

### runbook
面向人/agent 的可执行修复手册，按依赖各一份（Node、Git/Bash、CEF、WebView2、adl-server、网络下载、模型凭据）。唯一真源为 `adlo/resources/runbooks/`（Rune 壳 `include_str!` 内联进诊断单），`docs/runbooks/README.md` 仅为索引。固定五段：症状 / 检测命令 / 安装步骤 / 装后回填 / 回滚。

### 首启环境准备 (First-Run Provisioning)
首次启动时按固定顺序检查并补齐六项：Node.js / Git / Bash / CEF / DSH「Web 形态」/ OpenCode CLI，不可跳过。每项首次 + 3 次重试，失败跳过并继续；Node/Git/CEF 始终安装宿主托管，DSH/OpenCode 优先使用已有系统/宿主版本。结束后可「再次尝试」失败项，有失败项时环境组显示续接横幅，也可用环境组刷新图标重新运行。

---

## Rune 壳概念

### State（状态真源）
Rune 壳的状态真源是 `rune-app/src/lib.rs` 的 `State` 与各域模块（`shell.rs`、`workspace.rs`、`workspace_ui.rs`、`editor.rs`、`editor_ui.rs`、`terminal.rs`、`terminal_ui.rs`、`browser.rs`、`harness_ui.rs`、`periph.rs`、`patch_ui.rs` 等）。跨进程数据经 `transport.rs` 的 HTTP/WS 客户端加载，后台工作用 Rune `Latest`/队列驱动，刷新渲染树；不存在独立前端 Store 或 DOM。

### Transport（传输层）
`rune-app/src/transport.rs` 统一封装 `adl-server` HTTP/WS 调用与错误映射；桌面与 wasm32 共用同一调用形状，桌面专属辅助进程（CEF、PDF 渲染、媒体会话）经本地 socket 或子进程接入，Web 端明确降级。

### i18n 与主题
`rune-app/i18n/catalog.json` 是 zh-CN / en-US 词表真源，`gen-rune-i18n.mjs` 生成 `rune-app/src/i18n_catalog.rs`；`i18n.rs` 提供 `tr_live` / `translate` 与当前语言上下文，动态用户数据走 `dynamic_text` 不翻译。`theme.rs` 提供亮/暗语义 token 与 `ThemeMode`；用户偏好经 `/app/preferences` 持久化。

### 无头场景
`adlo-rune --scene <shell|ready|wizard|workspace|terminal|browser|error> --tree <json>` 渲染完整无头树用于自动化回归；`pnpm run e2e:rune` 逐一运行这些场景并校验渲染树非空。

---

## 项目形态

宿主侧包括架构底座（Rust crate 架构、`adl-server` HTTP/WS 服务、SQLite 持久化、日志系统）、Rune 桌面/Web 同源壳、CEF 浏览器引擎，以及工作区、终端、编辑器、浏览器、存储治理与系统能力。

---

## 功能域

### 编辑器 (Editor)
Rune 原生多标签 `TextEdit` 编辑器（`rune-app/src/editor.rs` / `editor_ui.rs`）：保存走 `/workspace/update-file`、脏标记、自动换行/行号/查找栏/大纲面板、Markdown 预览切换、语法高亮与补丁审查；差异查看走 `/workspace/change-preview` 与 `/patch/:id`。决策见 [ADR-0016](./docs/adr/0016-editor-save-pipeline-boundary.md)，经验见 [编辑器自动保存竞态](./docs/knowledge-base/interaction/editor-autosave-watcher-race-2026-11-08.md)。

### 工作区 (Workspace)
项目管理模块，支持 Git 操作（clone/commit/diff/worktree）、文件树、大纲解析、搜索。文件监听按「监听根」组织：当前工作区 + 侧栏全部已添加工作区各一个 watcher，批次带批次归属（`rootPath`）按工作区分发；只改 `.git` 而不动工作树的操作（commit/push 等）由 git 元数据通道覆盖（gitdir + commondir 双监听，白名单放行 HEAD/index/refs/logs，消费端按 `.git/` 前缀只刷 git 快照；决策见 [ADR-0018](./docs/adr/0018-multi-root-workspace-watchers.md) 与 [ADR-0019](./docs/adr/0019-git-metadata-watchers.md)）。文件树全量展示真实目录结构（主路径按目录懒加载、无全局节点预算，兼容全量树接口不按节点数截断，展开全部仅第一层），检索忽略按工作区由手动名单/`.gitignore` 开关与内置保护分层决定，文件名范围检索走后端完整遍历，watcher 仅忽略内置保护与临时后缀（决策见 [ADR-0056](./docs/adr/0056-full-file-tree-and-layered-search-ignore.md)）。Rune 壳入口为 `rune-app/src/workspace.rs` / `workspace_ui.rs`。

### 浏览器 (Browser)
桌面为 CEF OSR sidecar（`adlo/browser-engine`）经本地 socket 驱动，Rune 面板（`rune-app/src/browser.rs`）消费 `cpu_frame` / `tab_update` / 下载 / 扩展 / CDP 事件并展示书签、历史、站点规则与 CDP 账本；Web 端保留 iframe/受限降级。页面元数据/下载管理数据服务在 `adl-browser`，CEF 侧持久化书签/历史/站点规则与扩展 CRX，配置与安全边界见 [docs/architecture/current/builtin-browser.md](./docs/architecture/current/builtin-browser.md)。

### 终端 (Terminal)
伪终端管理模块。桌面与 Web 模式均由 Rust `adl-server` 的终端引擎（`crates/server/src/terminal_engine.rs` + `crates/ghostty-vt`，libghostty-vt）解析和输出二进制渲染帧，Rune 客户端 `terminal.rs` / `terminal_ui.rs` 自建帧解码与单元格绘制（无 DOM/xterm 运行时回退）；Web 模式要求 `adl-server` 可达，不可达时明确提示不可用。桌面 PTY 的 Windows 宿主优先用随包 OpenConsole（`conpty.dll` + `OpenConsole.exe`，原始 VT 透传），加载失败回退 in-box conhost（ADR-0050）。终端查找为可配置命令 `terminal.search`（默认 `mod+alt+f`），快捷键与系统/IME 保留组合隔离见 ADR-0061。后端引擎注册 OSC 52 / Kitty 剪贴板桥：仅纯文本、仅前台聚焦会话可读写宿主剪贴板，默认 fail-closed 并在失焦/切换/卸载时撤销焦点（ADR-0067）。WSL 发行版检测与注入见 ADR-0066：仅用户手动检测，检测快照与注入选择持久化；已注入且可用项进入三处 Shell 菜单，失效项移出菜单并在「终端」设置组置灰保留；宿主托管 OpenCode 生效时经受管 WSL 启动脚本在发行版内前置托管目录并保留用户 Linux 环境，发行版内已有原生 Linux `opencode` 时优先使用原生程序，未生效时不改动发行版 PATH（ADR-0068）。中心「新建终端」选择器的终端类型与绑定工作区独立于右侧面板持久化。

### 变更引擎 (Change Engine)
代码变更预览、应用、回滚、checkpoint 管理。位于 `crates/change-engine/`。

---

## 数据库

### SQLite (rusqlite)
本地持久化存储，通过 `r2d2` 连接池管理，`WAL` 模式。`sql/` 目录包含 schema 和索引 SQL 文件。

### Storage Layer
位于 `crates/storage/`，提供 CRUD 抽象、实体表宏、数据清理。

### 存储分类与占用
`adl-kernel::storage::StorageCategory` 定义可迁移分类与设置值路径；设置页占用由 `category_usage(category, path)` 统计，经 `category_statuses`（`crates/server/src/handlers/storage.rs`）输出。`Harnesses` 分类是单一目录（`<root>/harnesses/`，其下按工具分 `dsh/versions`、`opencode/versions`），占用统计与迁移预检（`category_roots`）同根。

### 整树自有分类
`adl-kernel::storage::whitelist::owns_entire_tree(category)` 标记「基目录下所有文件都归应用所有」的分类（Config / Harnesses）；`scan_foreign` 据此跳过整树扫描，避免对 harness 版本目录的大量文件做无意义遍历。

---

## 启动模式

| 模式 | 命令 | 引擎 | 终端 |
|------|------|------|------|
| Rune 桌面开发 | `pnpm run dev` / `dev:rune` | Rune 原生窗口 + 隔离 `adl-server` + CEF sidecar | Rune `terminal.rs` + adl-server 引擎（`/pty` WS） |
| Rune 浏览器预览 | `pnpm run dev:web` / `dev:both` | wasm32 预览 + 隔离 `adl-server`（`wasm32-unknown-unknown` + 匹配 `wasm-bindgen-cli`） | 同一份 `rune-app/src`，由预览注入 server URL |
| Rune Web 编译 | `cargo check -p adlo-rune --target wasm32-unknown-unknown` | 同一份 `rune-app/src` 编译到 wasm32 | Web 端依赖 `adl-server` 可达，否则明确降级 |
| 桌面无头 E2E | `pnpm run e2e:rune` | `adlo-rune --scene <scene> --tree` | 逐场景校验渲染树非空（不进 `check:all`） |

### 开发实例 (Dev Instance)
`pnpm run dev` / `dev:web` / `dev:both` 由 `scripts/run-rune-surface.mjs` 启动：每次运行在系统临时目录创建隔离数据根（`ADL_STORAGE_LOCATOR_PATH`、`ADL_LOG_DIR` 指向该目录），按工作树派生 `ADL_INSTANCE_ID`，启动 `adl-server --port 0 --data-dir <runDir>`，读取 `AD_SERVER_PORT` 后以 `ADL_SERVER_URL` 运行 `adlo-rune`；`dev:web` / `dev:both` 另启 loopback 预览服务并注入 server URL，支持 `--log-level` / `--log-mode` / `--log-dir` / `--keep-logs` 等日志参数；退出时清理子进程与临时目录（`--keep-logs` 保留）。每个工作树/每次运行的端口、数据根与日志目录互不共享。安装版数据根由 locator / 设置解析，见 [存储](docs/architecture/current/storage.md)。
