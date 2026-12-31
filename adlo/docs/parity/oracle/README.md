# R0 旧版 UI/UX Oracle 证据

旧版只读工作树：`slot-2/adlo`，固定 commit `5537c38cc`。本目录只保存采集结果，不保存旧源码。

## 启动与归属

```powershell
cd E:\AI-DIGITAL-LIFE\SourceWorkspace-worktrees\slot-2\adlo
$env:ADL_WEBVIEW_DEBUG_PORT='9335'
pnpm run dev:tauri
pnpm run dev:status
```

`dev:status` 记录 Vite `127.0.0.1:5175`、CDP `9335`、owner `slot-2`。采集完成后用 `pnpm run dev:stop` 停止；不修改 `slot-2` 源码。

## 归一化状态

采集壳基线时通过 CDP 临时把旧版 localStorage 归一到 docked 默认态（之后恢复原持久化值）：

- `adl:ui.rightPanelWidth = 380`、`adl:ui.rightPanelLastRestorableWidth = 380`
- `adl:ui.rightPanelMode = "docked"`、`adl:ui.rightCollapsed = false`、`adl:ui.leftCollapsed = false`
- `adl:ui.activeRightTool = "files"`，中心保持单个 launcher

主题通过 `ui-probe --theme light|dark` 或 CDP 设置 `data-theme` 后等待 260ms 再读 computed style。

## 文件

| 文件 | 内容 |
| --- | --- |
| `shell-light.png` / `shell-dark.png` | 1280×800，左栏展开 180、中心 launcher、右侧 docked 380、Files 激活 |
| `shell-styles-light.json` / `shell-styles-dark.json` | 同状态的 computed style 与几何（标题栏、左右栏、中心、ToolSwitcher、分隔线、布局/颜色 token） |
| `shell-styles.json` | 与 dark 版相同的稳定入口（兼容旧引用） |
| `shell-dom.json` | 标题栏按钮顺序/几何、tool tab 顺序、中心 launcher 文案与右侧面板宽度 |
| `title-menu-light.png` | Hamburger 根菜单（140×100，x=0 y=37） |
| `title-menu-view-light.png` | hover「视图」后的根菜单 + 子菜单（220px，x=143 y=72） |
| `settings-general-light.png` / `settings-general-dark.png` | 右侧 Settings · General，旧版 41px header / 160px 导航 / 280px 内容地板 |
| `settings-environment-light.png` / `settings-environment-dark.png` | 右侧 Settings · Environment 同布局 |
| `leftbar-sysmon-expanded-light.png` | R1：左栏 sysmon 展开态；实测 sysmon `0,469,180,331`，clipboard `0,36,180,433`；右面板为旧持久化 overlay 原态 |
| `leftbar-viewer-light.png` | R1：旧版剪贴板 viewer；panel `280,90,720,620`，header 39px、body 548px、footer 33px |
| `terminal-old-light.png` / `terminal-old-dark.png` | R4b：旧版右面板 TerminalPanel（docked 380、Terminal 激活、真实 PowerShell 双标签、左侧终端目录）；1280×800 |
| `terminal-old-styles-light.json` / `terminal-old-styles-dark.json` | 上述右终端基线的 computed style 与几何（面板/上下文/选择器/布局切换/目录/标签行/终端画布/区域动作） |
| `terminal-old-layout.json` | 上述右终端与中心终端的实测 DOM 几何、目录标签与工具栏控件（由 CDP `getBoundingClientRect` 输出） |
| `center-terminal-old-light.png` / `center-terminal-old-dark.png` | R4b：旧版中心终端（由入口页“打开终端”转换，终端类型/工作区选择后新建）；1280×800 |
| `center-terminal-old-styles-light.json` / `center-terminal-old-styles-dark.json` | 上述中心终端的 computed style 与几何 |
| `center-terminal-tabs-old-light.png` / `center-terminal-tabs-old-dark.png` | R4b：旧版中心终端独立标签与标题栏动作（中心活动标签 + 右侧目录仅列两个非中心标签）；1280×800 |
| `center-terminal-tabs-old-hover-light.png` / `center-terminal-tabs-old-hover-dark.png` | 上述中心标签悬停态（返回“在右侧面板显示”和关闭按钮显形、动作簇 46×22、gap2）；1280×800 |
| `center-terminal-tabs-old-styles-light.json` / `center-terminal-tabs-old-styles-dark.json` | 中心标签、标签文字、动作簇与按钮、终端目录的 computed style 与几何（亮/暗） |
| `center-terminal-tabs-old-hover-styles-light.json` / `center-terminal-tabs-old-hover-styles-dark.json` | 上述中心标签悬停态的 computed style 与几何（亮/暗） |
| `terminal-search-old-light.png` / `terminal-search-old-dark.png` | R4b：旧版终端搜索条（真实 PowerShell、右终端、空查询）；1280×800 亮/暗 |
| `terminal-search-old-styles-light.json` / `terminal-search-old-styles-dark.json` | 上述搜索条的 computed style 与几何；CDP 实测为输入框+计数、无上/下/关闭图标按钮 |
| `terminal-settings-wsl-old-light.png` / `terminal-settings-wsl-old-dark.png` / `terminal-settings-wsl-old-dark-injected.png` | R4b：旧版设置 Terminal 组 WSL 发行版页（真实检测结果 / 手动注入态）；1280×800 |
| `terminal-settings-wsl-old-styles-light.json` / `terminal-settings-wsl-old-styles-dark.json` / `terminal-settings-wsl-old-styles-dark-injected.json` | 上述 WSL 设置页的 computed style 与 DOM 几何（160px 设置导航、280px 内容、262×37 行、36×20 开关、徽标） |
| `terminal-group-menu-old-dark.png` / `terminal-group-menu-old-light.png` | R4b：旧版右终端目录工作区组“更多”菜单（该实例中移出该工作区禁用+hint、清空终端、新建终端、默认为 PowerShell 终端）；1280×800 |
| `terminal-group-submenu-old-dark.png` | R4b：旧版“默认为 {profile} 终端”二级菜单（PowerShell/pwsh/cmd 单选，PowerShell 勾选）；1280×800 |
| `terminal-group-menu-old-styles-dark.json` / `terminal-group-submenu-old-styles-dark.json` | 上述分组主菜单与默认终端二级菜单的 computed style 与 DOM 几何（min-w176 / 主菜单 padding4 / 行 h30 px12 / 子菜单 min-w120 / 右开+6） |
| `terminal-remove-confirm-old-dark.png` / `terminal-remove-confirm-old-light.png` | R4b：旧版“移出该工作区”确认对话框（真实工作区、遮罩+居中卡片）；1280×800 亮/暗 |
| `terminal-remove-confirm-old-styles-dark.json` / `terminal-remove-confirm-old-styles-light.json` | 上述确认框的 computed style 与 DOM 几何（全屏遮罩、480×174.58 卡片、标题/正文/取消/移出按钮） |
| `terminal-split-equal-old-dark.png` / `terminal-split-equal-old-light.png` | R4b：旧版中心终端均分双窗格（两块真实 PowerShell，均分 360/360，1px 列分割线）；1280×800 亮/暗 |
| `terminal-split-equal-old-styles-dark.json` / `terminal-split-equal-old-styles-light.json` | 上述均分分屏的 computed style 与 DOM 几何（`.adl-terminal-col-divider` 1px、bg `rgba(255,255,255,.08)`、hover `text-secondary`） |
| `terminal-split-free-old-dark.png` / `terminal-split-free-old-light.png` | R4b：旧版中心终端自由模式双窗格（两 pane 独立矩形、透明八向手柄、move 手柄默认隐藏）；1280×800 亮/暗 |
| `terminal-split-free-old-styles-dark.json` / `terminal-split-free-old-styles-light.json` | 上述自由布局的 computed style 与 DOM 几何（边 5px/角 10×10、move idle 20×4、opacity 0） |
| `terminal-split-free-hover-old-dark.png` / `terminal-split-free-hover-old-styles-dark.json` | 旧版自由布局 pane hover 态（move 手柄 opacity1、20×4 pill、`text-muted` 45%） |
| `terminal-split-free-grab-old-dark.png` / `terminal-split-free-grab-old-styles-dark.json` | 旧版自由布局 move 手柄 hover 抓取态（28×12、top3、bg `text-muted` 70%、cursor move） |
| `terminal-add-pane-tooltip-old-dark.png` / `terminal-add-pane-tooltip-old-light.png` | R4b：旧版中心终端增加终端按钮悬停富提示（蓝底方向字/箭头、标题、快捷键）；1280×800 亮/暗 |
| `terminal-add-pane-tooltip-old-styles-dark.json` / `terminal-add-pane-tooltip-old-styles-light.json` | 上述悬停提示的 computed style 与 DOM 几何（提示 192.03×34、区域 `220.98,73.5`） |
| `terminal-add-pane-menu-old-dark.png` / `terminal-add-pane-menu-old-light.png` | R4b：旧版增加终端四向菜单（上/下/左/右四项，方向高亮与快捷键）；1280×800 亮/暗 |
| `terminal-add-pane-menu-old-styles-dark.json` / `terminal-add-pane-menu-old-styles-light.json` | 上述四向菜单的 computed style 与 DOM 几何（244×144、四项 y 79/112/145/178） |
| `terminal-layout-card-old-dark.png` / `terminal-layout-card-old-light.png` | R4b：旧版中心终端均分双窗格自定义布局卡片（真实迷你图比例、红/橙身份色块、提示行）；1280×800 亮/暗 |
| `terminal-layout-card-old-styles-dark.json` / `terminal-layout-card-old-styles-light.json` | 上述卡片的 computed style 与 DOM 几何（卡片 `180,70,220,231`、minimap `193,111,194,136`、tile 96×134 padding2、padding12/gap8/radius6、亮/暗 card 底色） |
| `terminal-layout-card-swap-old-dark.png` / `terminal-layout-card-swap-old-light.png` | R4b：旧版自定义布局交换模式（选块、交换/撤回/取消按钮行）；1280×800 亮/暗 |
| `terminal-layout-card-swap-old-styles-dark.json` / `terminal-layout-card-swap-old-styles-light.json` | 上述交换模式的 computed style 与 DOM 几何（卡片 `180,70,220,248.5`、三按钮等宽行、禁用/可用态） |
| `terminal-empty-launcher-old-dark.png` / `terminal-empty-launcher-old-light.png` | R4b：旧版右侧终端目录空分组“新建终端”启动入口（默认目录组空态、行内按钮）；1280×800 亮/暗 |
| `terminal-empty-launcher-old-styles-dark.json` / `terminal-empty-launcher-old-styles-light.json` | 上述空组入口的 computed style 与 DOM 几何（entry `903,175.3125,179,62`、header 179×34、tree/empty/button 179×28、button `padding 2px 4px 2px 14px`、gap4、svg 12×12 `margin-left:6px`、12px/400、暗色文字 `rgb(154,154,154)`） |
| `r19-legacy-pane-activation-cdp.txt` | R4b：旧版分屏窗格激活行为 CDP 探针记录（左 pane 点击切换 `activePaneId`、`.adl-terminal-region-actions` 浮层点击不激活、真实双 PowerShell 右分屏 360/360） |
## 关键几何（1280×800，docked）

- titlebar `0,0,1280,36`；hamburger `0,0,32,35`；tab strip `40,0,924,35`；拖拽车道 `964,0,24,35`
- 右侧动作区 `988,0,292,35`：添加工作区 `989,0,36,36`、通知 `1026,-0.5,36,36`、面板切换三点 `1063/1099/1135,0,36,36`、窗口三点 `1172/1208/1244,0,36,36`
- CenterTabStrip：launcher tab `44,4.5,180,26`，`+` 在 tab 后 `236,6.5,22,22`
- shell body：左栏 `180×764`、中心 `720×764`、右 docked `380×764`；右面板 overlay 时宽 `1040` 贴右，中心保持 `360`
- ToolSwitcher：`903,36,377,31`；六个工具 tab 各 `30×30`；左栏 resize hit `173,36,8,764`；sysmon `0,727,180,73`
- Settings：header `903,67,377,41`；导航 `903,108,160,692`；内容地板 `280`，视口水平滚动；正文导航项 `37px` 高
- R1 左栏：sysmon 折叠 `73px`（header 30 + mini），展开 `331px`（header 30 + 内容最多 300）；clipboard viewer 为全窗口遮罩上的 720×620 panel，居中 `280,90`
- R2a 文件面板旧版基线：`shell-{light,dark}.png`（Files 激活、左侧文件导航 + 右侧 editor 双栏真实内容）。新 R2a 只交付惰性文件树与过渡工具栏，editor 双栏视觉在 R2c 对齐；新场景 `files` 的 golden 为 `rune-app/tests/golden/files-*.png`
- R2b 仍沿用 `shell-{light,dark}.png` 作为旧版 Files 面板/编辑器双栏基线；R2b 的搜索/操作表单/只读预览是过渡 UI，新增 golden `files-search-*`、`files-preview-light`、`files-outline-light`、`files-operation-light`，完整旧版工具栏与编辑器视觉待 R2c 收口。
- R2c1 将 `files-preview-light.png` 更新为真实编辑器，并新增 `files-editor-dirty-light.png`；旧版 Files 头部与导航器+编辑器双栏几何以 `shell-{light,dark}.png` 为硬基线，R2c2a（07）已对齐头部高度/180px 导航器/双栏，历史按钮仍为禁用态。
- R2c2a 已对齐 old Files 上下文头部（`min-height: 40px`）、180px 导航器 + 自适应编辑区双栏、导航折叠、搜索模式迁移与预览占位；新增 `files-nav-collapsed-light.png` 与预览切换 golden（R2c2b1 后替换为 `files-preview-code-light.png`）。文件历史仍为禁用态，实际预览、文件历史/右键菜单、外部 watcher 等由 R2c2b（08/09）收口。
- R2c2b1 已启用真实文件历史后退/前进并把预览占位升级为文本/代码只读与 Markdown 基础渲染；新增 `files-preview-code-light.png`、`files-markdown-preview-light.png`，旧 preview-placeholder golden 已移除。外部 watcher 已由 09 收口；图片/HTML 渲染/PDF/Office/音视频、更完整 Markdown、右键菜单、搜索残差与多工作区由 10 收口。
- R2c2b2 已接入外部文件 watcher 与“磁盘已修改”提示（不改变默认 golden）；图片预览由 10 收口，HTML 渲染/PDF/Office/音视频、更完整 Markdown、右键菜单、搜索残差与多工作区由 11 收口。
- R2c2c1 已接入工作区媒体端点与图片预览（`files-image-preview-light.png`，golden 37）；HTML 渲染/PDF/Office/音视频、更完整 Markdown、右键菜单、搜索残差与多工作区由 11 收口。
- R2c2d（11）已收口并补导航器多工作区列表侧栏、跨工作区操作目标、Markdown 链接/基础表格；Rune 54 项测试、37 张 golden、真实服务端端到端通过。HTML/PDF/Office/音视频预览、Markdown 代码高亮与每工作区独立展开树/DnD/工作区管理菜单明确延后到 `issues/12`（blocked by R5/R8）。
- R3a 已采集独立旧版 Changes 面板基线：`changes-old-{light,dark}.png`、`changes-old-styles-{light,dark}.json`（slot-2 commit `5537c38cc`、1280×800、docked 380、180px 导航、Changes 激活、真实 `Git-Test-Repository` 28 变更）。归一化键：`adl:ui.activeRightTool=changes`、`rightPanelWidth/LastRestorableWidth=380`、`rightPanelMode=docked`、左右均展开、`changes.statusFilter=[]`、`changes.navigatorMode=tree`、`previewEnabled=false`；采集后已还原旧实例 localStorage 并 `dev:stop`，slot-2 干净。
- R3a 旧版实测几何（docked）：右面板 `900,36,380,764`、Changes 面板 `903,67,377,733`、上下文工具栏约 `41.31px`、导航器 `903,108.31,180,691.69`、两行上下文各 `34px`、摘要区 `61px`（统计按钮 `44px`）、工作区头 `34px`、树行 `28px`、主区 `1083,108.31,197,691.69`。新版以 41px 工具栏、34px 上下文/工作区头、61px 摘要区、28px 树行对齐；分支/HEAD 收进工作区头第二行（旧版仅在仓库菜单显示）。
- R4b 已采集旧版 TerminalPanel 与中心终端基线（slot-2 commit `5537c38cc`、1280×800、docked 380、Terminal 激活）。归一化：`activeRightTool=terminal`、`rightPanelWidth/LastRestorableWidth=380`、`rightPanelMode=docked`、左右均展开、`navigatorCollapsed.terminal=false`、`sysmonCollapsed=true`；右面板创建 2 个 PowerShell 标签（真实会话）、中心通过入口页“打开终端”创建第 3 个终端。采集后已还原备份的全部 93 个 localStorage 键并重载验证 `activeRightTool=changes`、`terminal.tabs=[]`、中心为 launcher，`dev:stop` 后 slot-2 干净、无本工作树终端/服务进程残留（`D:\Adlo` 安装版实例不属于测试实例）。
- 旧版右 TerminalPanel 实测（1280×800，docked 380）：面板 `903,67,377,733`；上下文工具条 `903,67,377,41.3125`（padding `6px 8px`、gap 12px、亮 `rgb(248,248,248)`/暗 `rgb(20,20,20)`）；上下文下表面 `903,108.3125,377,691.6875`；终端目录导航 `903,108.3125,180,691.6875`（两行 34/33px 上下文头、12px/600 标题、标签行 `179×28`、左侧 14px 文本缩进）；终端主管 `1083,108.3125,200,691.6875`。上下文含目录折叠按钮、Shell/工作区 split pill `89×26`（主按钮 35.66、切换 53.34）、均分/自由分段控件 `83×30`（全圆角、亮/暗选中底 `rgba(34,34,34,0.04/0.06)`）、自动布局 `28×28`、增加终端 `28×28`、自定义布局 `28×28`、更多 `28×30`。区域动作浮层 `48×22` 位于 `1217,116.3125`，按钮 `22×22` 圆角 2px。
- 旧版中心终端：入口页转换后先显示“入口页 / 终端类型 / 绑定工作区 / 新建终端”选择卡（`360×220`，`360,308`，创建按钮 `318×42`），创建后中心面板 `180,36,720,764`、工具条 `31px`、终端画布 `180,67,720,733`，不显示左侧终端目录；旧版把该标签记录为 `location:"center"`（标题 `PowerShell 3`），右侧目录仍只显示 2 个 `location` 缺省标签。新版中心终端已实现创建前选择卡（终端类型/绑定工作区/新建终端/返回入口页），选择卡期间不自动创建 PTY，成功后关闭选择卡并绑定活动会话；Round 12 起 Rune 已将中心终端标签独立于右侧面板（中心标签由 `center_sessions` 归属，右侧目录只列 panel 会话；关闭中心标签真实 kill，返回面板保留同一会话），见下段。新版右终端已实现 180px 终端目录（含分组展开/折叠与组内新建）、目录分组“更多”菜单与独立默认终端策略、41px 上下文工具条与 Shell/工作区选择、偏好持久化、真实 Shell 检测动态菜单、WSL 显式检测/终端设置手动注入/失效发行版 guard、中心终端 31px 工具条与标题栏中心标签标题/返回/关闭动作及互斥的“更多”菜单、终端内搜索（历史+屏幕高亮/计数/环绕导航）与有界滚动历史，以及“更多”菜单（字号重排/边界线与活动高亮偏好/杀死并重建会话）、标签右键菜单（重命名/在中间区显示/删除，按指针定位）、中心/右侧分屏核心（Round 13：工具栏 `+` 创建真实 `/pty/create` 双窗格、独立 PTY 快照/输入/焦点/尺寸同步、窗格最大化与提升关闭；见 `feature-ledger.md` Round 13 段）。Round 14 已采集独立旧版分屏均分/自由布局亮暗与悬停/抓取 CDP 基线并实现均分/自由切换、边界线拖拽、自动布局恢复与自由窗格八向缩放/移动（见下条）。Round 19 已实现最近点击窗格语义（点击切焦点、动作按钮区不激活、点击已退出窗格在原位重建会话；旧版 CDP 记录见 `r19-legacy-pane-activation-cdp.txt`）；旧版只有自由窗格移动/缩放与布局卡交换，无独立跨窗格拖拽或分割线键盘调整。Round 20 已实现跨完整重启的终端标签恢复（`savedTabs` 保存面板/中心标签与窗格描述、布局、标题/标注/颜色/活动目标，重启后以真实新会话逐个重建并重映射，旧 PTY 不重连；验证证据 `r4b-terminal-restart-{save,panel,center}-live.*`；Round 17 的布局存档证据 `r4b-terminal-layout-persist-{equal,free}-live.*`）、侧栏“默认为终端”launcher 入口与完整 VT/复制粘贴/主题/鼠标选区/图片仍待后续（Round 16 已实现均分模式自定义布局卡片核心；旧版窗格最大化仅由动作按钮触发，无双击最大化）。
- 旧版终端搜索条（CDP，1280×800）：终端宿主 `180,67,720,733`，搜索条 `188,75,692,28`，输入 `197,80,628,18`；容器 absolute `top8/left8/right20`、padding `4px 8px`、gap `6px`、radius `6px`、1px 边框、无阴影，背景亮 `rgb(248,248,248)`/暗 `rgb(20,20,20)`；输入 `12px` UI 字体、行高 `18px`、透明无边框；计数 `min-width:40px`、`11px`、右对齐、`tabular-nums`、亮 `rgb(160,160,160)`/暗 `rgb(112,112,112)`。CDP 复核它**只有输入框与计数**，没有上/下/关闭图标按钮。Rune 搜索条已按此对齐：UI 字体 `12px`、输入高 `18px`、计数 `11px` 右对齐等宽数字（`tnum`）、`tokens.bg` 背景、无阴影，并以 `px9/py5` 补偿 Rune 1px 边框不参与布局盒的语义；右终端实测 `terminal-search` 高 `28px`、输入高 `18px`。旧版搜索结果的渲染器高亮颜色/选区细节尚未逐像素对齐，归完整 VT 残差。
- 旧版终端目录分组“更多”菜单（CDP，1280×800，dark，真实工作区 + PowerShell 标签）：主菜单锚定 more 按钮右侧+4、顶部对齐，`width:max-content`、`min-width:176px`、实测宽约 `200.27px`/高 `139px`、padding `4px`、`--bg-card #1a1a1a`（light `#fbfbfb`）、1px `rgba(255,255,255,.14)`、radius `6px`、shadow `0 10px 15px -3px rgba(0,0,0,.35), 0 4px 6px -4px rgba(0,0,0,.2)`；菜单项高 `30px`、padding `6px 12px`、font `12px`、radius `2px`、icon `14px`、gap `8px`；该旧实例中“移出该工作区”为禁用+hint，右侧有 `16×16` 的 `!` hint（11px/600 muted）；separator 高 1px、margin `4px`、`--border-subtle`。默认终端项 hover 打开 `adl-multitree-entry__menu--sub`：锚默认项右侧+6、顶部对齐、min-width `120px`、实测 `120×100`（3 个内置 profile）、shadow `0 4px 20px rgba(0,0,0,.3)`，每项 `role=menuitemradio`、`aria-checked`，选中项右侧 `✓` 12px/600。Rune 主菜单 `tokens.card`（暗 #1a1a1a/亮 #fbfbfb）、padding4、radius6、1px `tokens.border`、`shadow(10,15,.35)`、min-w176、行 h30/px12/gap8/icon14/hint16×16 已对齐；因 Rune 右栏宽 377/380（旧版主菜单在该实例中向右展开），主菜单改为 more 左侧翻转（right=more.x-4），子菜单仍右开+6；实测主菜单 `212.06×137`、子菜单 `120×98`（3 内置 profile）或 `120×128`（含注入 WSL 的第 4 项），登记为有意几何差异。Rune 现已启用“移出该工作区”真实动作（打开确认框、从共享注册表移除并清理已移植面板，见下段），保留 `!` hint；鼠标离开 150ms 延迟关闭二级菜单仍未实现，见 `feature-ledger.md`。
- 旧版“移出该工作区”确认对话框（CDP，1280×800，dark，真实工作区）：`.adl-confirm-overlay` 为 fixed 全屏 `1280×800` flex 居中，背景为 `color-mix(in srgb, var(--text-primary) 20%, transparent)`（dark 实测 `color(srgb 0.847059 0.847059 0.847059 / 0.2)`）；`.adl-confirm-dialog` 实测 `480×174.578`（`min-width:280px`、`max-width:480px`）、padding `16px`、radius `6px`、背景 `--bg-card`（dark `rgb(26,26,26)`、light 为 `--bg-card`）、1px `--border-subtle`、`--shadow-lg`，标题 `14px/600` 行高 `21px`、margin-bottom `8px`，正文 `12px`、按钮 `取消`/`移出该工作区` 为 ghost/危险按钮并保留 25.5–28.4px 高。Rune 确认层对齐为全 Shell 模态（`workspace-remove-layer/scrim/dialog`），卡片 `480×174.58` 居中、card/border/shadow/radius/padding、标题/正文/按钮层级、初始焦点在确认按钮，Escape/遮罩/取消关闭；Rune `--bg-card` 与旧 dark `#1a1a1a` 一致，亮暗 golden 见 `workspace-remove-confirm-{light,dark}.png`。
- Rune 工作区移除链路（`WorkspaceRemoveRequested/Confirmed/Removed`、`Effect::WorkspaceRemove` → `POST /api/v1/workspace/remove`）：仅从共享注册表移除并持久化/清 current，不删除磁盘文件；确认前按编辑器状态保存或丢弃未保存改动（保存中暂存待移除 id、失败/冲突丢弃草稿并发 Warning toast），确认成功后关闭并 kill 归属该工作区的终端会话、清其折叠态与默认 profile/工作区绑定、保留默认目录会话/剪贴板/磁盘目录，已移植的 Files/Changes/Terminal 共享 current 同步回退。离线/失败/`removed=false` 发 Error toast。真实证据 `r4b-workspace-remove-dialog-live.*`（确认框 `400,312.7,480,174.58`）与 `r4b-workspace-remove-live.*`（`/pty/list` running=false、`/workspace/list=[]`、`ui-state revision 2`、`directory.json` 保留目录与 `keep-me.txt`）；范围与残差见 `feature-ledger.md`。
- 旧版独立中心终端标签（CDP，1280×800，dark/light，真实中心 PowerShell + 右侧 2 个 panel 标签）：中心活动标签 `.adl-center-tab.is-active` 为 role=tab、aria-selected=true、data-actions=2，几何 `44,4.5,180,26`，padding `0 8px`、gap `6px`、radius `6px`、font `12px/400` 行高 `18px`；暗色 active 背景 `rgba(255,255,255,.12)`/文字 `rgb(216,216,216)`，亮色 `rgba(34,34,34,.1)`/`rgb(34,34,34)`。右侧动作簇 `.adl-clip-tab__actions` 宽 `46px`、高 `22px`、gap `2px`，静止 opacity 0、悬停 opacity 1；按钮为 22×22：返回 `adl-icon-btn--xs` aria-label“在右侧面板显示” (ArrowDownRight 12px) 位于 `172,6.5,22,22`，关闭 aria-label“关闭” (Close 12px) 位于 `196,6.5,22,22`。中心标签属于上方标题栏而非右侧面板，旧右侧目录 `.adl-multitree--terminal`（实测 `561,175.3125,179,624.6875`）只列两个非中心标签。旧版 `terminalSetLocation` 只改 location、`centerShowTerminalTab` 前移并 clamp 面板活动、`centerReturnToPanel` 移回面板并保留底层标签；中心关闭对 terminal ref 调 `terminalPtyRuntime.handleCloseTab` 真实关闭 PTY。Rune Round 12 对齐实现见 `feature-ledger.md`“R4b 独立中心终端标签段”：`center-terminal-old-*` 与新 `center-terminal-tabs-old-*` 基线逐项对照，亮暗 idle/悬停截图与 styles JSON 已保存；新版 `center-terminal` 场景改为独立 `term-center-fixture` 会话，标题栏标签几何与返回/关闭按钮按上述 CDP 值断言。
- 旧版中心终端分屏（CDP，1280×800，dark/light，两块真实 PowerShell）：均分模式容器 `180,67,720,733`，`.adl-terminal-col-divider` 实测宽 `1px`、高 `733px`、absolute、背景暗 `rgba(255,255,255,.08)`、hover 为 text-secondary、命中区由 `::after` 左右各扩 3px；自由模式八向手柄命中边 5px、四角 10×10（透明、对应 resize cursor），move handle idle 20×4、top4、left50%、translateX(-50%)、radius9999、`text-muted` 45%、opacity0，pane hover/focus-within 时 opacity1，move 自身 hover 时展开为 28×12 pill、top3、背景 `text-muted` 70%、z-index4、cursor move。Rune Round 14 已对齐：`center-terminal-free-slot-*` 稳定 key 绝对定位、透明八向手柄（边 5px/角 10×10，无 hover 背景）、move 外框 28×12 top4 内 20×4 pill（hover 外框 top4 与旧 top3 差 1px、无尺寸过渡动画登记为残差）；分割线由 7px 命中带与中心 1px 线组成（hover `text_secondary`，Rune 合成器无 DOM 伪元素级 1px 细节）。旧右侧 TerminalPanel 自由/均分复用同一组件，本轮基线采自中心终端，右侧沿用同一布局逻辑与真实证据 `r4b-terminal-divider-drag-live.*`、`r4b-terminal-free-drag-live.*`。

- 旧版增加终端按钮与四向菜单（CDP，1280×800，dark/light，中心终端）：按钮 28×28，点击按落点象限直接分屏（无浮层）；悬停富提示 `192.03×34`、区域 `220.98,73.5`，含方向字/箭头蓝底强调、标题与快捷键；四向菜单 `244×144`、四项（上/下/左/右）y 依次 `79/112/145/178`，每项含图标、标题、方向提示与右侧快捷键，悬停/键盘高亮使用浅色背景。Rune Round 15 已对齐为四象限复合按钮（对角切分）、`{prefix}-add-pane-tooltip` 富提示与 `{prefix}-add-pane-menu` 内联菜单；方向字/箭头蓝底与快捷键样式按 CDP 近似对齐（无 CSS 过渡动画），真实证据 `r4b-terminal-add-pane-tooltip-live.*`、`r4b-terminal-add-pane-menu-live.*`、`r4b-terminal-add-pane-split-left-live.*`、`r4b-terminal-add-pane-menu-split-live.*`，详见 `feature-ledger.md` Round 15 段。

- 旧版自定义布局卡片（CDP，1280×800，dark/light，中心终端均分双窗格）：卡片锚定工具栏自定义布局按钮下方，实测 `180,70,220,231`（交换模式高 `248.5`）、padding12/gap8/radius6、亮/暗 card `rgb(251,251,251)`/`rgb(26,26,26)`、1px border 与二级阴影；header 194×20、标题 `11px/600` 文本宽度 60、操作按钮 20×20；minimap `193,111,194,136`、radius2、亮/暗背景 `rgb(248,248,248)`/`rgb(20,20,20)`；tile 96×134、padding2、`cursor:grab`、内部色块 border1 radius2，身份色经 `color-mix(in oklab, var(--pane-tile-color) weight, var(--layout-card-tile-tint))`（亮 tint `#fff` weight `.52`、暗 tint `#000` weight `.68`），active 内描边，selected/drop/dragging 状态样式见 styles JSON；hint `11px` muted，底部交换行三按钮等宽 gap8。Rune Round 16 已对齐：`center-terminal-layout-card` `180,70,220,231`、minimap `193,111,194,136`、tile 内块 `[196,114,92,130]`/`[292,114,92,130]`（Rune 1px 边框不占内容盒故内块缩进 2px）、8 色身份色与 Oklab 混合权重一致、点选/拖拽交换/撤回/取消/单字符标注/点击外部与切 Free 关闭；差异为 Rune 无 DOM 过渡动画、拖拽中的平移/缩放动效为即时提交，右侧卡片宽度随右栏夹紧（min140）。真实证据 `r4b-terminal-layout-card-live.*`、`-swap-selected-live.*`、`-swap-confirmed-live.*`、`-swap-reverted-live.*`、`-label-live.*`、`-drag-live.*`。
- 旧版终端目录空分组“新建终端”入口（CDP，1280×800，dark/light，默认目录组无标签）：空态行 `.adl-multitree-entry__empty` 与行内按钮 `.adl-multitree-entry__empty-btn` 同宽高 179×28，按钮透明底无边框无圆角、flex row center gap4、padding `2px 4px 2px 14px`、IconPlus 12×12 `margin-left:6px`、12px/400、暗色文字 `rgb(154,154,154)`；entry 实测 `903,175.3125,179,62`，header 高 34、下方空行高 28、行间 1px。Rune Round 18 已对齐为空组末尾 `{prefix}-group-empty-{i}` 按钮（高 28px、全宽、`pl14/pr4/py2`、gap4、PLUS 12px `ml6`、12px/400 secondary、透明底、hover `tokens.hover` 并提升图标/文字到 `tokens.text`；离线禁用 opacity .45），默认目录组与工作区组、折叠隐藏/展开恢复；真实证据 `r4b-terminal-empty-launcher-hover-live.*`（空行 `903,204,180,28`、label=新建终端）与 `r4b-terminal-empty-launcher-create-live.*`（点击后真实创建第二 PowerShell 会话与 `terminal-tab-1`、空钮消失）。差异：Rune 按钮宽 180（旧 179 为父容器内容宽）、hover 背景为合成器纯色近似；该空组启动入口不等同于 WSL guard 三入口文案中的“侧栏默认为终端”菜单（后者由已交付的目录分组默认终端二级菜单承担）。
## 说明
- 旧版右侧内容（Files、变更、Settings 的正文行）与左栏真实剪贴板/系统监控数据不属于 R0 新实现；R0 只对齐壳、菜单、ToolSwitcher/单工具宿主、入口页与 Settings 外框布局。旧图用于后续 R1/R2/R3/R8 对照。
- 旧版 dark 截图在 Files 激活时右侧编辑器使用深色编辑器皮肤，因此壳基线以几何/computed style 与 light 截图的整体布局为主。

- 布局持久化行为对照（Round 17）：旧版以稳定 tab/pane 身份把 Equal/Free 布局树与自由 rect 写入 ui-state，重启后按标签/窗格身份恢复；Rune 已在 `adlo/docs/parity/feature-ledger.md` 记录 `paneLayouts` 存档格式、字段校验、活动根存档/同身份 hydrate 与真实证据（`r4b-terminal-layout-persist-equal-live.*` ratio 0.375，`r4b-terminal-layout-persist-free-live.*` mode=free 两个 freeRects）。该切片无新增视觉基线；旧版早期 `colFractions/rowFractions/rects` 字段迁移与跨完整重启的标签/PTY 身份恢复已在 Round 20 实现：标签/窗格描述与布局存 `savedTabs`，完整重启后旧 PTY 不重连，逐 pane 真实重建新会话并重映射根/pane id、树叶与 active 目标，失败清理已建部分并保留显式错误。
- 最近点击窗格行为对照（Round 19）：旧版 `TerminalPaneView` 根 `onPointerDownCapture` 在非 `.adl-terminal-region-actions` 时激活窗格；`handleSelectPane` 先设置活动窗格，无 live session 时 `activatePane` 原窗格重建；more 菜单 `killTarget` 取 `activePaneOf` 当前标签，`handleKillActivePane` 结束会话后重建同一窗格。旧版 CDP：真实双 PowerShell 右分屏得到左右各 360px，左 pane 点击后 `activePaneId` 从右 pane 切到左 pane，点击 actions 浮层（`474,75,48,22`）不切换。Rune Round 19 在 `TerminalFocusPane` 计算目标 `running`，`!running` 时经 `restart_terminal_session_at`（复用 WSL guard、离线/creating 短路）发起同 pane 替换创建；`split_pane_view` actions 行吸收点击，不激活窗格。新增测试 2 项（Rune 131→133）、真实证据 `r4b-terminal-recent-click-kill-live.*` 与 `r4b-terminal-exited-pane-respawn-live.*`（均已记录在 `feature-ledger.md`）；本切片无视觉变化，golden 82 张保持。跨完整重启的终端标签/会话身份恢复已在 Round 20 以 `savedTabs` + 新会话重建落地（不重连旧 PTY）。
- 跨完整重启终端标签恢复行为对照（Round 20）：旧版终端标签描述符（`adl:terminal.tabs` 的 id/title/workspaceId/profile/panes/activePaneId/location）与布局持久化；应用退出结束全部 PTY，重启恢复后 `useTerminalPtyLifecycle` 对当前标签中尚无 live session 的 pane 逐个 `activatePane` 创建新会话，切换标签时继续补齐。Rune 在 `TerminalPreferences` 增加 `savedTabs`/`activePanelRoot`/`activeCenterRoot`，恢复前保存面板与中心标签的 pane 顺序、shell/cwd/标题/标注/颜色、活动 pane 与根；`BootstrapLoaded` 启动恢复队列逐一发真实 `TerminalCreate`，`TerminalSessionCreated` 收集新 session 并在 tab 完整后重映射 `tab_panes`、`pane_active`、`tab_layouts`、free rects、中心 `CenterTab` 与标题/颜色，随后持久化；不可用/未激活 WSL profile 的 tab 跳过，失败 kill 已建新会话并清空存档计划。真实证据：同 data-dir 停止并重启服务端与 Rune 应用三轮，`r4b-terminal-restart-save-live.ui-state.json` 含 `savedTabs`（Build Tab 标题与三标签）、`r4b-terminal-restart-panel-live.*` 恢复 Build Tab 与四个新运行会话及 `adlo-restored-panel-ok` 输出、`r4b-terminal-restart-center-live.*` 恢复中心双窗格与 ratio 0.3889 布局；旧会话在重启后不再存在，新会话均为新进程，不伪造旧输出；视觉 golden 82 张保持不变。
