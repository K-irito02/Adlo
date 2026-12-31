# Adlo

Adlo（阿洛）是本地优先的桌面工作环境，在同一个应用中承载工作区、编辑器、终端、浏览器与外部 Harness 管理，并在 `slot-1` 分支以 Rust + Rune 从零重写桌面与 Web 同源应用。本文件是 Adlo 领域语言的唯一规范来源；实现落点与架构见架构文档与 ADR。

## Language

### 产品与边界

**Adlo（阿洛）**:
产品名；英文 `Adlo`，中文「阿洛」。新体系所有标识统一使用完整前缀 `adlo` / `ADLO_`，覆盖 crate、二进制、环境变量、CLI、协议字段与配置键。
_Avoid_: `adl` 前缀（仅旧备份与旧桌面 Oracle 保留）、AI Digital Life

**Rune**:
Adlo 的 Rust 原生 GUI 框架（`anomalyco/rune`），同一套源码面向桌面与 wasm32；本地参考仓位于 `references/rune`。
_Avoid_: WebView 壳、Electron 桌面

**旧桌面 (Oracle)**:
`main` 与 `slot-2` 分支中的旧 Tauri + React 桌面应用，只读保留用于功能行为对照与回退；其源码不进入新实现。
_Avoid_: 旧版代码、legacy app

**旧版 UI/UX 基线 (Legacy UI/UX Baseline)**:
`slot-2` 分支冻结 commit `5537c38cc` 的旧 Tauri + React 桌面界面；作为后续 Rune UI 的视觉、交互与文案唯一 Oracle，通过旧版 dev 实例 + CDP 采集对照。
_Avoid_: 设计参考、旧前端可直接照搬

**功能等价 (Behavioral Parity)**:
新旧版对同一用户流程产生相同的可感知结果与约束；自 R0 起，UI/UX 以旧版 slot-2 为硬基线，布局几何、颜色、字体/图标、文案、键位与鼠标/键盘/焦点流程必须等价，不要求 DOM/CSS 或渲染抗锯齿逐像素一致。有意且用户可感知的差异必须记录在功能对等账本。
_Avoid_: 像素 1:1、DOM/CSS 照搬、新设计豁免

**功能对等账本 (Feature Ledger)**:
逐能力记录旧版行为、新实现落点、验证证据与状态的账本；没有验证证据的能力不得标为对等。
_Avoid_: 功能清单、迁移表

**功能切片 (Feature Slice)**:
可独立运行、验收、回退的垂直实现单位；一次只推进一个切片，先确定测试接缝与验收证据。
_Avoid_: 功能模块、迭代批次

**旧备份 (Legacy Backup)**:
备份目录中承载旧规则、文档、历史计划、脚本与旧源码的只读归档地，不再拷回工作区。
_Avoid_: 历史仓库、归档目录

### 架构

**adlo-protocol**:
前后端共享的契约 crate：HTTP/WS DTO、事件、错误码、协议版本与 schema。
_Avoid_: 公共包、shared types

**adlo-domain**:
纯领域模型与用例 crate：不直接执行文件、网络或系统 I/O，内部按领域模块组织。
_Avoid_: 业务层、core crate

**adlo-adapters**:
领域端口的适配实现 crate：SQLite、文件系统、Git、PTY、CEF、进程、系统能力与 HTTP 客户端等。
_Avoid_: 基础设施层、infrastructure

**adlo-server**:
薄适配进程：负责配置、依赖装配、HTTP 路由、WebSocket、认证、日志与生命周期；本地 sidecar 与远程 Web/移动客户端复用同一核心。
_Avoid_: 后端服务、API server

**adlo-rune**:
Rune UI 应用 crate（包名 `adlo-rune`，桌面可执行文件 `adlo`），内部按应用、壳、设计、组件基础、功能域、平台、传输、国际化与资源分层。
_Avoid_: 前端、client crate

**Port / Adapter（端口 / 适配器）**:
Port 是领域层声明的能力接口，Adapter 是平台或基础设施在 `adlo-adapters` 或 Rune 平台层给出的实现；领域与 UI 不直接触碰操作系统能力。
_Avoid_: 接口层、驱动

**State / Reducer / Effect**:
Rune UI 持有一个组合各域状态的单一根 State；Reducer（纯更新）只改状态；Effect 描述待执行的 I/O 或异步任务，由运行时执行并回传事件。
_Avoid_: 全局变量、副作用函数

### 界面区域（Shell Regions）

**标题栏 (Titlebar)**:
壳顶部整行：应用菜单、中心标签条、拖拽车道、工作区/面板控制与窗口控件。
_Avoid_: 顶栏、Header

**左栏 (Left Sidebar)**:
壳左侧三区：上区为剪贴板历史头部与工具条，中区为剪贴板历史搜索、列表与空态，下区为系统监控头部与迷你/详情。
_Avoid_: 左侧栏、Sidebar

**中间区 (Center Area)**:
壳中部主区域：入口页或当前中心标签内容（文件、终端、浏览器等）。
_Avoid_: 主区域、Main

**右侧面板 (Right Panel)**:
壳右侧区域，内部划分为导航栏、工具栏、左侧边栏上区域、左侧边栏下区域与主内容显示区域五区。
_Avoid_: 检查器、Inspector

**导航栏 (Navigation Bar)**:
右侧面板顶部的工具切换图标条与面板控制。
_Avoid_: 工具条、Tab bar

**工具栏 (Toolbar)**:
右侧面板中当前工具的上下文工具条。
_Avoid_: 操作栏、Action bar

**左侧边栏上区域 (Left Sidebar Upper)**:
右侧面板内当前工具内部左侧栏的上半区，例如文件树或工作区列表。
_Avoid_: 文件栏、Upper pane

**左侧边栏下区域 (Left Sidebar Lower)**:
右侧面板内当前工具内部左侧栏的下半区。
_Avoid_: 下侧栏、Lower pane

**主内容显示区域 (Main Content)**:
右侧面板内当前工具的主内容区，例如编辑器、差异、浏览器或终端。
_Avoid_: 工作区面板、Content

**框架基础态 (Skeleton Shell)**:
M1 阶段只以细线划分壳区域并放置基本标题与占位，不填充完整业务内容，用于建立稳定的壳结构与验收基线。
_Avoid_: 空壳、线框稿

### 设置与环境

**环境依赖 (Env Dependency)**:
应用运行所需的外部依赖，固定为 `node`、`git`、`bash`、`cef`、`dsh`、`opencode`；`webview2` 已移除。
_Avoid_: 外部工具、运行时依赖

**来源模式 (Source Mode)**:
环境依赖的来源选择：`auto`（自动检测）、`system`（系统安装）、`host`（宿主托管）、`custom`（指定路径）。
_Avoid_: 安装方式、来源类型

**宿主托管 (Host Source)**:
由应用下载并安装到新数据根下的依赖副本。
_Avoid_: 内置依赖、托管版本

**CEF 系统来源 (CEF System Source)**:
探测系统已有 CEF 分发（环境变量与常见路径）并校验可执行文件、必需文件与版本基线；找不到时显示未安装，不静默回退到其他来源。
_Avoid_: 系统浏览器、Chrome 来源

**首启环境向导 (First-Run Provisioning)**:
全新数据根首次启动时按固定顺序 `node → git → bash → cef → dsh → opencode` 准备环境依赖的流程；与环境设置页共用同一后端状态与动作。
_Avoid_: 初始化弹窗、安装向导

**全新数据根 (Fresh Data Root)**:
新实现使用的独立数据目录与新 schema；不读取或兼容旧 `adl` 数据，也不提供旧数据导入器。
_Avoid_: 旧数据目录、用户数据迁移
