# Adlo 文档总索引

> 规则：设计、架构、ADR、对等账本、领域术语、功能规格与工单集中在本目录；模块级约定就近放模块 `README.md`。根目录只保留 `AGENTS.md` 导航地图与 `README.md` 简介。
> 文档按 Matt Pocock 工程技能格式组织：术语使用 `GLOSSARY.md`；ADR 一决策一文（`adr/NNNN-slug.md`）；规格使用 to-spec 模板（`features/<slug>/spec.md`）；工单使用 to-tickets 模板、每票一文件（`features/<slug>/issues/NN-slug.md`），以 `Blocked by` 声明阻塞边、`Status` 记录翻牌状态。

| 区域 | 文件 | 内容 |
| --- | --- | --- |
| 术语 | [GLOSSARY.md](./GLOSSARY.md) | 领域语言与 `_Avoid_` 规范用词 |
| 架构 | [architecture/overview.md](./architecture/overview.md) | 分层、crate、运行时拓扑、协议、状态模型、跨平台边界 |
| 架构 | [architecture/module-layout.md](./architecture/module-layout.md) | 目录、模块职责、依赖方向、文件约定 |
| 设计系统 | [design-system/README.md](./design-system/README.md) | Adlo 主题、token、组件库与验收方式 |
| 对等 | [parity/feature-ledger.md](./parity/feature-ledger.md) | 旧版能力 → 新版切片 → 验证证据账本 |
| ADR | `adr/0001`–`0013` | 架构决策记录（一决策一文，无独立索引文件）；`0011` 为旧版 UI/UX 硬基线，`0012` 为壳 UI 状态持久化，`0013` 为官方大型组件复用与小型 UI 旧版对齐分工 |
| 规格 | [features/m0-foundation/spec.md](./features/m0-foundation/spec.md) | M0 干净骨架、设计系统基座与验证基座 |
| 工单 | `features/m0-foundation/issues/` | M0 逐票垂直切片（`01`–`05`） |
| 规格 | [features/m1-shell-settings-environment/spec.md](./features/m1-shell-settings-environment/spec.md) | M1 壳框架态、设置基础与环境首启 |
| 工单 | `features/m1-shell-settings-environment/issues/` | M1 逐票垂直切片（`01`–`07`） |
| 规格 | [features/m2-legacy-ui-parity/spec.md](./features/m2-legacy-ui-parity/spec.md) | M2 旧版 UI/UX 对等：R0 旧壳 → R1–R8 按可见区域切片 |
| 工单 | `features/m2-legacy-ui-parity/issues/` | R0a/R0b、R1、R2a/R2b/R2c1/R2c2a/R2c2b1/R2c2b2/R2c2c1/R2c2d、R3a/R3b/R3c、R4a 已落地；R4b（`issues/18`）进行中（中心终端与独立中心标签、中心/右侧分屏核心与自由布局（均分/自由切换、边界线拖拽、恢复自动布局、自由窗格移动/缩放）、四向分屏按钮与键盘菜单、分屏自定义布局卡片（真实迷你图、点选/拖拽交换、撤回/取消、单字符标注与身份色）、布局持久化、跨完整重启终端标签恢复、右侧多标签、终端目录与分组“更多”/独立默认终端策略、移出工作区确认与真实移除、标签右键菜单、重命名与批量关闭、窗口尺寸动态同步、WSL 检测/设置手动注入/失效 guard、最近点击窗格语义与点击已退出窗格原位重建、鼠标选区与复制粘贴、基础 ANSI SGR 颜色/属性已完成）；延后项 `issues/12`/`issues/16` |
| 规格 | [features/m2-legacy-ui-parity/r2-workspace-files-spec.md](./features/m2-legacy-ui-parity/r2-workspace-files-spec.md) | R2 工作区/文件面板八票规格（`issues/04`–`11` 已落地，高级平台延后项见 `issues/12`） |
| 规格 | [features/m2-legacy-ui-parity/r3-changes-panel-spec.md](./features/m2-legacy-ui-parity/r3-changes-panel-spec.md) | R3 变更面板规格：`issues/13`–`15` 已完成；patch review/高级 Git 交互延后至 `issues/16`（blocked by R6/R8） |
| 规格 | [features/m2-legacy-ui-parity/r4-terminal-spec.md](./features/m2-legacy-ui-parity/r4-terminal-spec.md) | R4 终端规格：`issues/17`（真实 PTY/右侧单终端，已完成）、`issues/18`（多标签/分屏/目录/profile/中心终端，当前前沿） |
| 对等 | [parity/oracle/README.md](./parity/oracle/README.md) | 固定 slot-2 commit 的 dev/CDP 证据链与 R0 旧版对照图 |
| 调研 | [research/rune-react-migration.md](./research/rune-react-migration.md) | Rune 官方 React→Rune 迁移指引与 Markdown/Diff 等官方组件复用边界（基于钉版源码/示例的调研报告） |

## 规划状态

- 已拍板：平台优先级、重写形态、分层 crate 与 UI 模块、状态与异步模型、设计系统基线、命名前缀、协议与移动端连接、数据策略、旧源码归档策略、M1 范围，以及 [旧版 UI/UX 硬基线 ADR 0011](./adr/0011-legacy-ui-ux-hard-baseline.md) 与 R0–R8 顺序。
- 工作树现状（2027-01-01）：旧 Rune/后端源码已归档到备份（600 个文件）并移出实现目录；M0 `01`–`05`、M1 `01`–`07` 已完成并回归通过。M2 R0 旧壳、R1 左栏、R2 文件面板、R3 变更面板、R4a 真实 PTY/右侧单终端、R4b 中心终端共享会话/创建前选择卡/独立中心终端标签与标题栏返回/中心 31px 工具条与右侧分屏核心（独立 PTY 窗格、聚焦/输入、等分尺寸同步、最大化提升与关闭）/分屏自由布局（均分/自由切换、边界线拖拽、恢复自动布局、自由窗格移动/缩放、边框偏好隐藏分割线）/四向分屏按钮与键盘菜单（缺角四象限直接分屏、方向键与 Enter/Space/Escape 菜单循环回焦、Alt+Shift+方向快捷键、悬停富提示）/均分模式自定义布局卡片（真实迷你图、点选/拖拽交换、撤回/取消、单字符标注、身份色、自动关闭）/布局持久化（均分/自由布局 ui-state 存档与同身份恢复）/跨完整重启终端标签恢复（保存面板/中心标签、窗格描述、布局、标题/标注/颜色/活动目标，重启后以真实新会话逐个重建并重映射）/最近点击窗格语义（点击切焦点、动作按钮区不激活、点击已退出窗格在原位重建会话）/终端鼠标选区与复制粘贴（原生拖拽/双击/三击与 Shift+点击扩展、暗/亮旧版选区底色、Cmd/Ctrl+C 复制、Cmd/Ctrl+V 与 Shift+Insert 粘贴、纯文本/图片/文件分流）/基础 ANSI SGR（Ghostty 基础 16 色/256 色/真彩色、粗体/暗色/斜体/下划线/反显，屏幕与滚动历史）/当前屏幕纯文本 URL（http/https）识别与单击打开（悬停指针反馈、拖拽/选区不误触）/终端主题与光标（`--bg-terminal` 暗 `#0c0c0c`/亮 `#f8f8f8`、DECTCEM/DECSCUSR 形状、失焦空心块与聚焦 600ms 闪烁、备用屏幕/滚动区域/常用控制序列）/终端目录与标签行旧版对齐（34px 分组头与文件夹折叠按钮、悬停操作/渐隐与当前目录选择、点击外部清除、右键指针定位分组菜单与 150ms 子菜单延迟、profile 图标与标签悬浮“在中间区显示/关闭”按钮）/右侧多标签/标签右键菜单/会话重命名与批量关闭/180px 终端目录（分组折叠与组内新建、空分组“新建终端”启动入口、分组“更多”菜单与独立默认终端策略、移出工作区确认与真实移除）/Shell 与工作区选择/偏好持久化/真实 Shell 可用性检测动态菜单/WSL 显式检测、终端设置页手动注入与失效发行版 guard/窗口尺寸动态同步/终端“更多”菜单（字号重排、显示偏好、杀死并重建会话）/有界滚动历史与贴底滚轮查看/终端内搜索均已落地并留下契约/场景/golden/端到端证据（Rune 278 项测试、82 张 golden、真实服务契约 35+2+3+5 项、适配器 268 项、插件内核 127 项、browser-engine 46 项、domain 31 项、protocol 24 项）；旧版 TerminalPanel、中心终端、中心标签亮暗与悬停态、分屏均分/自由布局亮暗与悬停/抓取态、四向分屏按钮悬停与菜单亮暗基线、自定义布局卡片亮暗与交换态、目录空组新建终端亮暗、目录亮暗/悬停/当前/右键菜单基线、终端选区亮暗、基础 ANSI SGR 亮暗、网页链接亮暗、WSL 设置、分组“更多”菜单与移除工作区确认框 CDP 基线也已采集到 `docs/parity/oracle/`。R2 平台残差延后到 `issues/12`，R3 patch review/高级 Git 延后到 `issues/16`；R4（`issues/18`）已收口（Round 26：键盘/IME/鼠标/OSC 8/Kitty 图片/扩展 SGR/宽字符/reflow/滚动/搜索/主题），R5 浏览器（R5a CEF OSR 真实引擎/运行时/Rune 宿主、R5b 新标签页快捷/端口/背景、R5c 页面输入转发、R5d 书签/历史/导航器/搜索引擎、R5e 下载账本与面板已落；R5f 偏好/默认浏览器已落，视频背景/DSH auth token/页面剪贴板/Range 续传/导入导出 UI/跨重启恢复/新场景基线等为残差）、R6 Harness（R6a 网络源/版本管理、R6c DSH 运行时与 launcher/端口冲突/重启确认已落；R6d/e 延迟源切换/启动恢复/OpenCode shims 为残差）、R7 插件（R7a 内核/服务端/面板、R7b 分类树/搜索/拖拽/持久化已落；R7c Web 沙箱/总线/内容脚本/翻译运行时为残差）、R8 设置与壳（R8a 设置搜索/重置/General/Workspace/Shortcuts/About、R8b Storage 只读状态/Browser 设置/默认浏览器/Open-method/Environment、R8c 通知中心/更新检查/冲突通知已落；Storage 迁移/树缓存/运行期挂起与 Agent hook/更新下载安装/缩放菜单为残差）（侧栏“默认为终端”经核实即分组默认终端二级菜单，Round 10 已有、Round 24 补齐右键入口；完整重启标签恢复已实现，不重连旧 PTY；旧版自由窗格移动/缩放与布局卡交换已实现，无独立跨窗格拖拽/边界线键盘调整功能；旧版窗格最大化仅由动作按钮触发，无双击最大化；Rune 已实现），见 `features/m2-legacy-ui-parity/r4-terminal-spec.md`。

## Agent 技能与迁移调研

- Rune 官方技能已安装到 `.agents/skills/rune/SKILL.md`（来源 [anomalyco/rune 的 `skills/rune/SKILL.md`](https://github.com/anomalyco/rune/blob/dev/skills/rune/SKILL.md)，采集时上游 `dev` commit `b27124079799ab5d5407731666c77e72c2858424`，sha256 `363EA9E83F469B2B60831C488B102C1C311B27278EC4BC5A14614A1843740B35`；与本地钉版 `references/rune` 的 skill 一致）。`.agents/skills/` 与 `.agents/.skill-lock.json` 属本机第三方技能，按仓库约定被忽略、不入库；安装记录在 lock 的 `rune` 项。
- Rune 官方 React→Rune 迁移建议与 Markdown/Diff 等官方组件审计见 [research/rune-react-migration.md](./research/rune-react-migration.md)。
