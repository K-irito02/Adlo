# 架构与实现说明

本文档记录 Adlo的架构概念、实现落点与文件路径。规范用词（术语定义与同义项禁用）见 [GLOSSARY.md](./GLOSSARY.md)；架构决策索引见 [docs/adr/README.md](./docs/adr/README.md)；本文档不重复定义术语。

---

## 架构概念

### 双根结构
项目仓库分为两个根目录：根目录负责规划与治理（文档、规则、配置），`adlo/` 负责实际代码实现（Rust 后端 + 前端 UI）。

### 浏览器与壳迁移态（Rune + CEF）
桌面壳迁向 Rune（`adlo/rune-app`，桌面与 wasm32 共享源码），桌面浏览器迁向 CEF 158.1.0 OSR sidecar（`adlo/browser-engine`，本地 socket 线协议），CEF 作为环境基础依赖在首启按 `node → git → bash → cef → dsh → opencode` 准备，设置中为只读行。桌面 WebView2 浏览器路径与旧 profile 已移除；Tauri 过渡壳保留至 Rune 壳替换。Web 端浏览器保留 iframe/受限降级，CEF 仅桌面。决策见 [ADR 0071](docs/adr/0071-rune-shell-and-immediate-webview2-removal.md)、[ADR 0072](docs/adr/0072-cef-osr-engine-and-adlo-release-chain.md)、[ADR 0073](docs/adr/0073-cef-as-env-base-dependency.md)，现状与边界见 [内置浏览器](docs/architecture/current/builtin-browser.md)。

### 双端一致性
所有功能必须在 **Tauri 桌面应用** 和 **浏览器模式** 中保持**功能行为一致**。由于两种模式的运行环境不同（Tauri 有 Rust 后端 + SQLite + 系统 API，浏览器仅有 WebView + Web API），实现策略可以因环境而异。通过统一接口抽象（如 `TerminalOutputStore`、`PreviewBridge`）隔离环境差异，消费端不感知底层实现。新增 IPC 方法需同步实现 `tauri-bridge.ts` / `preview-bridge/` / `mock-bridge.ts` 三层桥接。

### 主工作树与槽位（Worktree Slot）
**主工作树**指仓库本体 `SourceWorkspace/`（常驻 `main`，只做集成与全量验证）；**槽位**指 `SourceWorkspace-worktrees/slot-N/` 这类长期持有的 git worktree 目录，分支在其中轮换复用。并发会话按 **一分支 = 一工作树 = 一会话** 分配，工作树共享对象库（不重复克隆），并通过仓库外的会话注册表 `.sessions/<session>.json` 声明占用。操作手册见技能 [parallel-branch-development](.agents/skills/parallel-branch-development/SKILL.md)（唯一真源）。

### 检索结果分页窗口（Search Window）
文件面板内容检索的结果数量以窗口 `{ offset, limit }` 分页返回：后端"跳过 offset → 收满 limit → **多探一条**判定 `hasMore`"，`hasMore` 为精确值（"恰好取尽"≠"被截断"）；安全阀 5000 由服务端钳制，调用方无法绕过。常量 200/5000 为**跨语言契约**（TS `searchWindow.ts` ↔ Rust `search.rs`，两侧钉值测试，见 `.agents/rules/cross-language-constant-contract.md`）。前端四端桥共享同一归一化与切片语义（`shared/ipc/searchWindow.ts`）。UI 侧对应「加载更多」「显示全部」与「!」结果上限说明卡。

---

## 架构模式

### 命名空间投影 (Namespace Projection)
模块通过自己的导出命名空间暴露类型，消费者通过命名空间限定符访问：`import { Config } from "./config"` 后通过 `Config.ID`、`Config.Info` 引用。避免扁平化导入导致的命名冲突。对应本项目：`crates/types/src/types/`（adl-types）中共享类型的组织方式。

### Global 节点 vs Location 节点
服务生命周期管理策略：
- **Global 节点**：进程级单例，如 Database、Git、全局配置
- **Location 节点**：每工作目录独立实例，如 Config、Permission

对应本项目：进程级单例（`adl-logging` 的 tracing 初始化、SQLite 连接池）vs 工作区级实例（`workspace`、`pty` 提供的工作区级能力）。errors crate 只是错误类型定义，并非服务节点。

### Service + Layer 依赖注入
每个领域模块定义三要素：Service 接口声明（方法签名）、Layer 实现绑定（具体实现注入）、节点定义（依赖关系声明）。对应本项目：Rust 中 `trait` 定义 + Tauri `manage()` 状态注入模式。

### Schema 驱动类型系统
使用结构化 Schema 定义公共数据模型作为前后端契约层：
- 所有公共类型在一个独立层定义（本项目对应 `crates/types/`（adl-types）独立 crate）
- 使用 branded types 增强类型安全（如工作区 ID 而非裸 `String`）
- 契约默认只读，运行时可变性显式声明
- 通过 serde 序列化/反序列化确保跨语言边界一致性

---

## 后端概念

### Tauri Command
Tauri 的 IPC 调用机制。前端通过 `invoke()` 调用 Rust 后端函数，后端通过 `#[tauri::command]` 宏暴露命令。返回类型统一为 `Result<T, AppError>`。

### AppError
统一的错误枚举类型，位于 `crates/errors/`。所有 IPC 错误都通过此类型传播，禁止使用裸 `String` 错误。

### Kernel
共享常量与存储/配置基础设施 crate（`app_info`、`config`、`config_watcher`、`events`、`storage/`），使用 `serde` 序列化。跨端公共类型契约在独立 crate `crates/types/`（adl-types），经 `ts-rs` 导出到前端 `kernel/` 桶导出。

### EntityTable
`storage` crate 中的宏，用于自动生成 SQLite CRUD 操作代码，减少样板代码。

### Layer (adl-logging crate)
Tracing 日志系统的配置层，支持文件输出和结构化字段。

### Sidecar
桌面端启动的独立后端子进程（当前 Tauri 模式）。

### Harness 版本 UI（单一通用卡片）

DSH 与 OpenCode CLI 共用一张版本卡片 `features/harness/HarnessVersionCard.tsx`，只消费
`HarnessVersionBridge` 接口（版本状态、目录、任务、安装/更新/回退/卸载/重装/取消）；
卡片不读任何 store，工具差异全部落在适配器：

| 层 | 关键内容 |
|---|---|
| 通用卡片 | `features/harness/HarnessVersionCard.tsx`：来源三态、当前版本单值读数、检查更新（含更新徽章）、双通道选择、进度与取消、卸载二次确认；「系统安装」真实生效（`HarnessVersionSourceStatus.systemManaged`）时隐藏当前版本行（管理三行另由 `managed` 门控，含待切换来源），`slotContext.systemManaged` 供插槽复用同一事实 |
| 桥接接口 | `features/harness/harnessVersionBridge.ts`：卡片唯一依赖的接缝（测试注入假桥）；`managed`（含待切换/钉住系统）与 `systemManaged`（仅真实生效）刻意分开 |
| 操作会话状态 | `features/harness/harnessVersionOps.ts`：按 `opsKey` 保存快照/忙碌/任务/行内错误，跨设置组卸载存活；快照写回按 store 代际守卫，空闲且无行内错误才回收 |
| DSH 适配器 | `features/dsh/dshVersionBridge.ts`：把 DSH store/actions 映射为桥；运行态与来源读数经 `DshVersionReadout` 插槽注入 |
| DSH 组外壳 | `features/dsh/DshSettings.tsx`：块头锚点 `anchorFor('dsh','version')`、运行状态与手动重启卡 `anchorFor('dsh','runtime')`、只读来源摘要卡 `anchorFor('dsh','source')`、组级重置 |
| OpenCode 适配器 | `features/opencode/opencodeVersionBridge.ts` + `OpencodeSettings.tsx`（终端可用性插槽） |

状态在 `stores/slices/dshSlice.ts`、动作在 `stores/actions/dshActions.ts`；样式为
`styles/regions/harness-version.css`（卡片）+ `styles/regions/dsh-settings.css`（组内控件）。
「最新预发布」取官方预发布桶（semver 降序）首位，不跟随可能滞后的 `dist-tags`；检查更新徽章
按两个通道各自是否有更新独立显示，toast 先按当前版本过滤候选、只播报发布时间较晚的通道
（时间缺失回退版本序，见 ADR 0042）。
设置搜索索引的 `dsh/version`、`dsh/runtime`、`dsh/source` 锚点与 `dsh` / `opencode` 分组标识保持不变。

**卡片行显隐矩阵**（术语见 GLOSSARY「管理项 / 系统托管 / 待切换来源」，实现见上表两处派生值）：

| 状态（偏好 / 解析 / 运行态） | 管理项 | 当前版本行 | OpenCode 终端开关 |
|---|---|---|---|
| 解析 = 宿主托管（偏好 auto 或 host） | 显示 | 显示 | 显示 |
| 解析 = 系统安装（偏好 auto 或 system） | 隐藏 | 隐藏 | 隐藏 |
| 待切换来源 = 系统安装（本次解析仍为原来源） | 隐藏 | 显示 | 显示 |
| 偏好 = 系统安装但解析 = 无（本机没有系统副本） | 隐藏 | 显示（读数「未安装」） | 显示 |
| 解析 = 无（偏好 auto / host） | 显示 | 显示（未安装 / 版本未知） | 显示 |

运行中实例不改变上表（显隐只按解析结果判定）；它只影响「当前版本」读数与解析提示的措辞。

### DSH 宿主渲染

dsh 基于 npm 发布，启动方式为 `npx @deepseek-ai/dsh@<version> --profile web --no-open`。在应用中作为**普通浏览器标签**承载于中心的多标签宿主（`location='center'` + `isDsh`），面板↔中心为同一原生 WebView 的位置移动；关闭 dsh 标签即彻底退出 DSH 进程（`dsh.close(false)`），DSH 进程不跨重启保留；持久化的 DSH 浏览器标签重启后恢复，并由 DSH 启动恢复在创建 WebView 前刷新到本次认证入口（端口占用/失败静默跳过，见 ADR 0035）。DSH 标签只按同源且属于 DSH 应用页的 URL 识别；同端口接口与插件面板页面不视为 DSH 入口，不被复用、移动或随重启/卸载关闭（ADR 0035 修订）。

DSH 手动重启可从设置面板 DSH 组运行状态卡、入口页 DSH 行尾或 3080 本地端口卡片右键菜单发起，三处共用确认框，确认后才调用重启且执行中禁用，不自动新建标签（OpenCode CLI 不提供手动重启，见 ADR 0070）。运行状态只展示真实探测的「运行中 / 未运行」compact 徽章；401 运行态指纹只匹配 DSH 0.2.3+ host gate（`Connect to this Host` + `Enter a login token or link`），2xx 以正文包含 `DeepSeek Harness` 子串判定。

### Harness 版本管理 (Harness Version)
dsh 与 OpenCode CLI 共用的版本内核，位于 `crates/harness-version/`：版本目录、选中/回退/卸载、安装任务、来源解析与目录限量由通用层承担，工具差异集中在 `spec.rs` 的 `HarnessSpec` 描述符（DSH = npm 通道；OpenCode = 平台包 tarball 通道，含 1.x `opencode-ai` 与 2.x `@opencode/cli` 两条包线）。DSH 的运行态（端口/标签/auth）仍在 `crates/server/src/handlers/dsh.rs`。

### OpenCode CLI
以命令行形式运行的 harness。版本安装到 `<harnesses>/opencode/versions/installed/<version>/bin/opencode.exe`（直接下载 npm 平台包，不经 node）；每个版本目录内的 `.adl-package` 记录所属包线（1.x / 2.x 的预发布版本号无法从 major 区分）。版本来源解析为宿主托管时，新建终端会把该 `bin` 目录前置到会话 PATH，并额外注入托管数据库/XDG 变量与 2.x 的 `--standalone` shim（见 ADR-0005、ADR-0010、ADR-0011），不写系统/用户环境变量。WSL 发行版会话无法继承 Windows PATH，宿主托管生效时改由受管 WSL 启动脚本在发行版内前置托管目录并把托管环境变量经 `WSLENV` 传递；包装脚本在发行版内已有原生 Linux `opencode` 时优先执行原生程序，仅找不到时才回退托管 Windows 可执行文件（避免隐藏旧 conhost 接管终端查询与重绘），未生效时不改动发行版 PATH 与用户既有文件（见 ADR-0066、ADR-0068）。

### Harness 获取 (Provisioning)
安装包不预置任何 harness 版本。首启环境准备把 DSH 与 OpenCode CLI 作为任务清单中的两项：本机已有（系统或宿主）直接就绪；否则按下载源拉取最新正式版，无正式版退最新预发布版。失败不阻塞应用，可随时在对应设置组重试。

### Download Source
可配置的下载源系统，位于 `crates/download-source/`。支持 npm 仓库地址、镜像源（如 npmmirror）、代理设置与「自动检测选源」（仅 `source_mode=auto` 时生效，手动选择后不再自动覆盖）。配置文件为 `<data_dir>/config/download-sources.json`。

代理三态 `auto | manual | none`（界面文案：自动检测 / 自定义 / 关闭）：`auto` 在构建 HTTP 客户端前对代理端点做 TCP 预检（5 s 缓存），不可达即静默改用直连，真实状态经 `/dsh/source-status` 的 `proxyEffective` 暴露给设置面板；`manual` 失败如实报 `proxy_unreachable`，不静默绕过。探测（`test_source`）与真实下载共用同一套代理解析与回退决策，失败按 `proxy_unreachable / network / http / unknown` 分类后由前端本地化。版本目录请求启用 reqwest `gzip` 并把超时放宽到 60 s（OpenCode 完整 packument 约 25 MB / 12k 版本，gzip 后约 3.6 MB）。代理解析与 reqwest 同源：同一 scheme 下 `HTTP(S)_PROXY`（非空即胜出，即便不可解析）→ Windows 注册表 `ProxyServer` → `ALL_PROXY`；注册表读取 `HKCU\Software\Microsoft\Windows\CurrentVersion\Internet Settings` 的 `ProxyEnable / ProxyServer / ProxyOverride`（直连名单同步生效）。PAC（`AutoConfigURL`）与 hyper-util 一样不解析，因此「未检测到代理，当前直连」的文案成立。两项决策记录见 [ADR-0006](./docs/adr/0006-proxy-auto-silent-direct-fallback.md)（自动回退/手动不回的取舍）与 [ADR-0007](./docs/adr/0007-auto-preference-vs-resolved-source.md)（下拉显示偏好、解析与可用性分列）。

### 环境依赖 (Env Dependency)
应用运行所需的六项外部依赖：`node`、`git`、`bash`、`webview2`、`adlserver`、`netprobe`。由 `crates/adl-env/` 的 provider 检测/安装，状态经 adl-server 的 `GET /env/status` 暴露（`EnvStatus`：六依赖状态 + 任务快照 + `dataDir` + `dshReady`）。

宿主副本与用户指定路径的**可用性**不只看状态：adl-server 启动、install/uninstall 成功、来源切换、设置指定路径时，会把对应目录做**依赖目录注入**（`adl-env::path_env::path_dirs` + `server::env_path`，ADR-0012），新终端、dsh 宿主拉起与内部 git 子进程因此真正使用该版本；既有 PTY 不回溯。`auto` 宿主优先、其次指定路径，`system/custom` 不静默回退到宿主（ADR-0007）。就绪计数与诊断单只统计可检测项（五个版本依赖 + 网络连通）；模型凭据是引导项，不参与计数。Node/Git 安装前会对候选下载源并发做 128 KiB Range 探测并按耗时排序，安装下载流式上报字节进度（无 `Content-Length` 仍推进 `done`），暂存成功后才切到落位阶段（ADR-0063）。

### 宿主托管 (Host Source)
依赖的一种来源类型：由应用自己下载并安装到数据目录的副本（区别于系统已安装版本）。实际来源由 `auto`（宿主优先）/`system`/`host` 三种偏好解析，强制来源缺失时返回 `none` 而不静默降级。宿主版本由 `crates/adl-hosted/` 托管。

### env-baseline.json
环境依赖的最低/稳定版本基线资源（`adlo/src-tauri/resources/env-baseline.json`，随包发布）。记录 node stable 与 dist 源、git stable/tag/asset/base、webview2 minimum，以及 node/git 各自资产的 `sha256` 钉死哈希（安装前完整性校验；钉死版本不可被镜像替换）；用于判定 `meetsBaseline` 与安装版本。

### runbook
面向人/agent 的可执行修复手册，按依赖各一份（Node、Git/Bash、WebView2、adl-server、网络下载、模型凭据）。唯一真源为 `adlo/frontend/src/app/features/environment/runbooks/`（前端 `?raw` 内联），`docs/runbooks/README.md` 仅为索引。固定五段：症状 / 检测命令 / 安装步骤 / 装后回填 / 回滚。

### 首启环境准备 (First-Run Provisioning)
首次启动时按固定顺序检查并补齐五项：Node.js / Git / Bash / DSH「Web 形态」/ OpenCode CLI，不可跳过。每项首次 + 3 次重试，失败跳过并继续；Node/Git/Bash 始终安装宿主托管，DSH/OpenCode 优先使用已有系统/宿主版本。结束后可「再次尝试」失败项，有失败项时环境组显示续接横幅，也可用环境组刷新图标重新运行。

---

## 前端概念

### Store (Zustand 状态管理)
前端全局状态管理，采用**切片合并模式**（Sliced Store Pattern）。每个功能域拥有独立 slice，通过 `slicedStore.ts` 合并为单一 Store。

### Bridge (桥接层)
前端与后端的通信抽象层，分为三层：
- **Tauri Bridge**：生产环境，通过 `invoke()` 调用
- **Preview Bridge**：浏览器开发模式，通过 HTTP API 调用
- **Mock Bridge**：纯前端模拟，用于测试

### IPC 域拆分
桥接层按功能域拆分为多个子接口文件（`shared/ipc/` 目录），每个域文件定义该域的接口类型。新增域时按 [新增 IPC 域清单](./docs/development/adding-an-ipc-domain.md) 逐项接线（Rust handler/路由、四端桥接、store、UI、i18n、契约测试）。

### 中心标签（Center Tab）
中心多标签宿主中的标签，`kind` 为 `launcher`（统一入口页 `CenterEntryPage`，三入口：deepseek harness / 浏览器 / 终端；标签与 `+` 按钮显示「新建入口页」）/`browser`（浏览器视图）/`terminal`（终端视图）。浏览器/终端中心标签通过 `refId` 指向底层标签；底层标签以 `location: 'panel' | 'center'` 标记所属宿主，位置排他。面板的破坏性操作（关闭/清空/删除）跳过 `location === 'center'` 的标签；标题栏标签条支持切换、真关闭与移回对应面板。中心终端选择器与空白新建标签页右上角提供「返回入口页」按钮：点击后当前中心标签就地变回入口页（空白浏览器标签同时关闭并回收）；该按钮不用于右侧面板新建标签页、已导航页面或已有终端会话。

### 浏览器宿主会话隔离（UDF Isolation）
WebView2 的 `PreferredColorScheme` 在同一用户数据目录（UDF）会话内实际是环境级全局（上游 WebView2Feedback #4920），曾把主界面 WebView 的 `prefers-color-scheme` 一起改写。UDF 拓扑默认由「共享浏览配置文件」让中心与面板共用默认 UDF，关闭后中心走独立 `webview/center`、静默走 `webview/silent`。主题同步按是否与主界面共享默认 UDF 分流：共享默认 UDF（面板 / 共享模式中心 / fail-open）走每 WebView CDP `Emulation.setEmulatedMedia`；独占独立 UDF 保留原生同步 `PreferredColorScheme`（首帧生效）。代价：独立 UDF = 独立空 profile，中心与面板的 Cookie/localStorage/登录态互不共享（中心升级后需重新登录一次）；后端主题另有"是否已显式同步"状态位，启动窗口内用创建时刻前端值，防重启首帧落到硬编码默认主题。决策记录见 [ADR-0001](./docs/adr/0001-browser-udf-isolation.md)。

### 面板接缝发丝线（Seam Hairline）
中心区与右侧面板浏览器原生 WebView2（面板导航器收起时）会贴到面板左缘并覆盖原拖拽手柄命中带。最终方案：右侧面板 `border-left: 3px solid transparent` 占 3px 位置，`.adl-rightpanel::before` 以 `background: var(--seam-hairline)` 绘制整高 3px 极光渐变发丝（`--accent` 蓝 → `--accent-violet` 紫 → `--accent-orange` 琥珀，亮暗主题各自取值；用户 2026-12-21 通过原型选定 E 方案）；中区内容/WebView 在发丝左侧结束，右面板内容/WebView 从发丝右侧开始，两侧无额外留白/内边距。同一位置覆盖 3px `resize-handle`（`left: -3px; width: 3px`），悬停/按下/拖拽时同一根线仅换色为 `--text-secondary`（宽高/位置不变），右面板折叠时 `::before` 隐藏（`display: none`）。此前为贴边场景引入的 6px 透明子 WebView 桥接条（`adl-divider-strip` + `divider_strip_*` 命令 + `siblingWebviewNonce`）已退役删除。

### 着陆页背景与视频舞台
着陆页的自定义背景以素材托管方式保存：桌面端复制到应用数据目录 `adl-backgrounds/` 并用 asset 协议读取，浏览器端存 IndexedDB + object URL；不使用 data URL，也不设业务层大小上限。视频背景由模块级隐藏主 `<video>` 单一解码，各可见着陆页只有 `<canvas>` 镜像（面板、中心、弹窗预览共用进度与音频）；隐藏时继续播放但静音。决策记录见 [ADR-0036](./docs/adr/0036-background-video-shared-stage.md)。

### Branded Types（标记类型）
编译时名义类型（nominal typing）模式，定义在 `frontend/src/shared/branded.ts`。使用 TypeScript `unique symbol` 交叉类型实现零运行时开销的类型安全：
- `WorkspaceID`、`TerminalSessionID` 等 ID 类型
- 赋值时必须显式转型（`asWorkspaceID(str)`），防止 ID 类型间混用
- 桥接层保持使用 `string` 传输，前端边界处通过 `as string` 剥离品牌

### Typed Error Classes（类型化错误类）
前端定义在 `frontend/src/shared/typedErrors.ts`，17 个具体错误类（其中 15 个对应 Rust `AppError` 变体，另 `InvokeError`、`PreviewApiError` 为前端专用；Rust 端共 18 个变体，`Timeout` / `RateLimit` / `AuthError` 无对应前端类，经 `fromIpcErrorCode` 回落到 `InternalError`）。支持 `instanceof` 判断，`fromIpcErrorCode(code, message)` 工厂函数从 IPC 错误码转换。

### EventBuffer（事件缓冲区）
前端定义在 `frontend/src/shared/eventBuffer.ts`，泛型缓冲区类，用于收集高频事件
（终端输出）后批量刷出，减少 React re-render 次数：
- `flush()` — 清空并返回所有缓冲事件
- `drainWithReconciliation(mergeKey, reducer)` — 按 key 去重合并
- `scheduleFlush(callback)` — 微任务级批量刷新

### ConfigTransform（可重放配置变换）
前端 `frontend/src/app/stores/configStateMachine.ts` 和 Rust `crates/kernel/src/config.rs` 共同实现，采用可重放的配置变换模式：
- `createConfigState(base)` — 创建状态 + transform 日志
- `applyTransform(state, transform)` — 应用变换并追加日志
- `reloadFromBase(base, transforms)` — 在新基线上重放
- `rollbackLastTransform(state)` — 撤销最后一次变换

### Design Token
设计系统的基础原子值，定义在 `frontend/src/design-system/tokens.ts`。包含 ShadowToken、ColorToken、SpacingToken 等类型。

---

## 项目形态

宿主侧包括架构底座（Rust crate 架构、Tauri 壳层、安全边界 capability 权限策略、SQLite 持久化、日志系统）、工作区、终端、编辑器、浏览器、存储治理与系统能力。

---

## 功能域

### 编辑器 (Editor)
前端代码编辑器面板，基于 CodeMirror，支持多标签页、语法高亮、diff 对比。存盘链与外部变更跟手见 `adlo/frontend/src/app/stores/editorSavePipeline.ts` 与 `stores/actions/editorActions.ts`；决策见 [ADR-0016](./docs/adr/0016-editor-save-pipeline-boundary.md)，经验见 [编辑器自动保存竞态](./docs/knowledge-base/interaction/editor-autosave-watcher-race-2026-11-08.md)。

### 工作区 (Workspace)
项目管理模块，支持 Git 操作（clone/commit/diff/worktree）、文件树、大纲解析、搜索。文件监听按「监听根」组织：当前工作区 + 侧栏全部已添加工作区各一个 watcher，批次带批次归属（`rootPath`）按工作区分发；只改 `.git` 而不动工作树的操作（commit/push 等）由 git 元数据通道覆盖（gitdir + commondir 双监听，白名单放行 HEAD/index/refs/logs，消费端按 `.git/` 前缀只刷 git 快照；决策见 [ADR-0018](./docs/adr/0018-multi-root-workspace-watchers.md) 与 [ADR-0019](./docs/adr/0019-git-metadata-watchers.md)）。文件树全量展示真实目录结构（主路径按目录懒加载、无全局节点预算，兼容全量树接口不按节点数截断，展开全部仅第一层），检索忽略按工作区由手动名单/`.gitignore` 开关与内置保护分层决定，文件名范围检索走后端完整遍历，watcher 仅忽略内置保护与临时后缀（决策见 [ADR-0056](./docs/adr/0056-full-file-tree-and-layered-search-ignore.md)）。

### 浏览器 (Browser)
内嵌 WebView（Tauri 模式）和 iframe（浏览器模式）面板，支持多标签页、书签、历史记录。网站元数据缓存（favicon data-URI + 标题）为三层架构：Tauri 端 `crates/browser/src/site_meta_cache.rs`（SQLite）、浏览器端 preview JSON 文件（`.adl-cache/`）、前端内存层 `siteMetaCache.ts`（唯一渲染真源）。下载卡片以 `download_history` 为骨架合成单列表，叠加瞬时文件状态（存在 / 非默认位置 / 缺失）；文件状态只在打开卡片、路径变更与窗口聚焦时刷新。重新下载复用原记录 id，目录迁移只搬下载记录中的文件；决策见 [ADR 0039](./docs/adr/0039-download-card-file-state-and-migration.md)。

书签是独立实体（`BookmarkEntry { id, url, title, addedAt, lastModifiedAt, sourceTabId? }`），落 `browserBookmarkSlice`（条目与全局索引）、`browserBookmarkFoldersSlice`（自建目录树，字段 `entries`）、`bookmarkTransferSlice`（批量导入）。树节点用 `tabId` 只表示活标签页、`bookmarkId` 表示书签条目（见 [ADR 0017](./docs/adr/0017-bookmark-transfer-and-identity.md)）。收藏身份键 `bookmarkUrlKey`（协议 + 主机含端口 + 归一化 path/query）与 URL 级/条目级取消入口见该 ADR 决定 8。

导入导出的实现落点：编解码纯函数 `app/features/bookmarks/bookmarkHtml.ts`，导出选择树 `collectExportTree.ts`，两个对话框与宿主 `BookmarkTransferDialogs.tsx`（挂在 `App.tsx`，菜单项只负责开关），落盘走通用能力 `shared/ipc/fileSave.ts`（Tauri `app_save_file` / dev 预览路由 `/file/save` / 浏览器 `Blob` 下载）。

### 终端 (Terminal)
伪终端管理模块。桌面与浏览器模式均由 Rust `adl-server` 的终端引擎（`crates/server/src/terminal_engine.rs` + `crates/ghostty-vt`，libghostty-vt 1.1.0）解析和输出二进制渲染帧，前端 `TerminalView` 用自建 WebGL2 主渲染器 / Canvas2D 降级绘制（无 xterm.js 运行时回退）；浏览器模式要求 `adl-server` 可达，不可达时明确提示不可用。渲染器按整数设备像素网格、NEAREST 图集与几何矩形绘制块元素/受支持框线，彩色 emoji 走独立彩色纹理批次保留原生 RGB，支持宽字符 2 格反色光标、IME 预编辑覆盖层（仅纯文本单元格右移、背景/几何字形/边框固定、光标随输入法选区移动）与 OSC 22 鼠标指针形状（`/pty` 控制事件 `mouseShape`）。桌面 PTY 的 Windows 宿主优先用随包 OpenConsole（`conpty.dll` + `OpenConsole.exe`，原始 VT 透传），加载失败回退 in-box conhost（ADR-0050）。终端查找为可配置命令 `terminal.search`（默认 `mod+alt+f`），快捷键与系统/IME 保留组合隔离见 ADR-0061。视图重挂/重新可见时引擎在 `SetHidden(false)` 重放当前 `scrollbar`（含 `mouseTracking`）与已宣布的 OSC 22 `mouseShape`，普通 shell 不广播隐式 `Text`；活动窗口高亮默认关闭，可手动开启并持久化（ADR-0062）。后端引擎注册 OSC 52 / Kitty 剪贴板桥：仅纯文本、仅前台聚焦会话可读写宿主剪贴板，默认 fail-closed 并在失焦/切换/卸载时撤销焦点（ADR-0067）。WSL 发行版检测与注入见 ADR-0066：仅用户手动检测，检测快照与注入选择持久化；已注入且可用项进入三处 Shell 菜单，失效项移出菜单并在「终端」设置组置灰保留；宿主托管 OpenCode 生效时经受管 WSL 启动脚本在发行版内前置托管目录并保留用户 Linux 环境，发行版内已有原生 Linux `opencode` 时优先使用原生程序，未生效时不改动发行版 PATH（ADR-0068）。中心「新建终端」选择器的终端类型与绑定工作区独立于右侧面板持久化。

### 变更引擎 (Change Engine)
代码变更预览、应用、回滚、checkpoint 管理。位于 `crates/change-engine/`。

---

## 数据库

### SQLite (rusqlite)
本地持久化存储，通过 `r2d2` 连接池管理，`WAL` 模式。`sql/` 目录包含 schema 和索引 SQL 文件。

### Storage Layer
位于 `crates/storage/`，提供 CRUD 抽象、实体表宏、数据清理。

### 存储分类与占用
`adl-kernel::storage::StorageCategory` 定义 10 条可迁移分类与 1 个设置值路径；设置页占用由 `category_usage(category, path)` 统计，经 `category_statuses`（`src-tauri/src/commands/storage.rs` 与 `crates/server/src/handlers/storage.rs` 各一份）输出。`Harnesses` 分类是单一目录（`<root>/harnesses/`，其下按工具分 `dsh/versions`、`opencode/versions`），占用统计与迁移预检（`category_roots`）同根。

### 整树自有分类
`adl-kernel::storage::whitelist::owns_entire_tree(category)` 标记「基目录下所有文件都归应用所有」的分类（Config / Harnesses）；`scan_foreign` 据此跳过整树扫描，避免对 harness 版本目录的大量文件做无意义遍历。

---

## 启动模式

| 模式 | 命令 | 引擎 | 终端 |
|------|------|------|------|
| Tauri 桌面 | `pnpm run dev:tauri` | Tauri WebView2 | TerminalView + adl-server 引擎（Rust `crates/server`，`/pty` WS） |
| 浏览器预览 | `pnpm run dev:preview` | Vite | TerminalView + adl-server 引擎（`/pty` WS，要求 adl-server 可达；无后端时终端不可用） |
| 双端启动 | `pnpm run dev:both` | Tauri + Vite（真实双端验证用 `dev:tauri` + `dev:preview`） | 各自连接 adl-server 引擎；不保留 xterm 或 Vite 假终端回退 |

### 开发实例 (Dev Instance)
以 `pnpm dev*` 从某个工作树启动的应用实例：`scripts/instance-id.mjs` 为槽位目录派生 identifier 后缀并把 storage locator 落到 `<worktree>/adlo/.adl-instance/`（在 `target/` 外，`cargo clean` 不会删除）（主工作树沿用默认身份，与正式安装共用数据）；`scripts/dev-port.mjs` 分配 `5173+N` 稳定前端端口并生成实例令牌，`vite` 以 `strictPort` 绑定，启动器用 `GET /__adl_dev_instance__` 校验「应答的是不是自己 spawn 的 vite」。
