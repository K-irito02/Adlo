# 18: R4b 终端对等 — 多标签/分屏、目录与 profile、中心终端

**What to build:** 在 R4a 真实 PTY 基础上对齐旧版终端面板与中心终端：共享会话注册表、多标签/分屏、工作区终端目录、profile/workspace 选择器、中心终端宿主、动态尺寸同步、复制粘贴/搜索/主题/滚动历史、完整 VT 渲染、WSL 与会话恢复。

**Blocked by:** 17: R4a 真实 PTY 与右侧单终端

**Status:** in-progress

- [x] 共享 PTY 会话运行时与右面板/中心终端双宿主（同一 `TerminalUiState`、同一服务端会话与轮询，不重复创建；跨重启持久化注册表仍未实现）
- [x] 多标签：新建独立 PTY、切换保留各自屏幕、后台/活动标签关闭触发对应 `/pty/kill`、活动关闭回退到剩余标签（名称按 `PowerShell`/`PowerShell 2` 风格编号）
- [ ] 分屏布局、焦点与窗口尺寸动态同步
- [x] 标签重命名/批量关闭：双击或目录行重命名按钮进入内联编辑，自动聚焦全选，Enter/失焦提交去空白标题，空值/Escape 取消；清空全部关闭所有标签并清理标题
- [x] 终端目录导航器与 Shell/工作区选择器：右侧 180px 目录按工作区分组（含默认终端目录组），34/33px 上下文头与 28px 行、切换/关闭/清空与整体折叠；Shell/工作区 split pill 与菜单驱动真实新建会话的 `shell`/`cwd`
- [x] 独立默认终端目录会话与目录组内新建（默认目录 `cwd: null` / 指定工作区 `root_path`），分组展开/折叠，新会话自动展开所在组
- [x] 终端 UI 偏好持久化：所选 Shell、绑定工作区、目录整体折叠、分组折叠写入 `UiState.shell.terminal`，Bootstrap 恢复时校验 Shell 后应用
- [x] Shell 可用性检测与动态菜单：PATH 检测 powershell/pwsh/cmd（Unix bash/pwsh/sh），服务端 `/pty/profiles`，Rune 菜单只展示实际检测结果，失败回退平台默认并显式提示
- [ ] WSL 发行版检测、WSL profile 与配置名称本地化等残差
- [x] 中心终端入口与创建前选择卡：入口页“打开终端”、launcher 转换、终端类型/绑定工作区/新建终端选择卡、返回入口页、关闭按钮与共享会话；选择卡期间不自动创建 PTY，点击新建后才创建真实会话；中心 31px 工具条且标题栏显示活动会话名
- [ ] 完整 VT 渲染/滚动历史/复制粘贴/搜索/主题/鼠标选区/图片/WSL 与更精细 ANSI 兼容
- [x] 旧版 TerminalPanel 与中心终端 CDP 亮暗基线采集：`terminal-old-*`、`center-terminal-old-*`、computed style 与 `terminal-old-layout.json`；旧实例 localStorage 已还原并停止
- [ ] 按基线完成其余视觉对齐（独立 center 标签、目录与工具栏细节），并为最终场景/golden/契约/证据收口、翻 F-14

## 说明

- R4a（17）已交付真实 PTY 服务端与右侧单终端；R4b 入口已随切片逐步启用，尚未实现的能力仍明确禁用，不建立假终端或第二个 PTY 运行时。
- 旧版 `TerminalPanel.tsx` 与 `workspace-terminal` 是硬基线；先统一共享会话模型，再接中心宿主，避免右面板与中心各自维护会话副本。
- R4b 首段已完成：入口页“打开终端”启用并把当前 launcher 转为终端标签；已有 PTY 会话由右面板与中心终端共同渲染/轮询（同一 `TerminalUiState`、同一服务端 session，无第二个 PTY）；无会话时进入中心终端会触发 R4a 自动创建流程；关闭中心标签保留服务端会话（由右侧终端继续使用或后续会话管理回收）；跨重启恢复/会话注册表持久化未完成。
- 本轮证据：`center-terminal` 场景与 `center-terminal-{light,dark}.png`（golden 47→49），端到端 `r4b-center-terminal-live.*` 显示真实 PowerShell 输出 `adlo-center-pty-ok`；入口页不可用脚注更新为“DeepSeek 与浏览器入口将在后续切片接入”，因此所有含入口页的 golden 同步刷新；Rune 74 项、契约 16 项、适配器 33 项与全量 check 通过。
- 多标签段已完成：`TerminalUiState` 保存 `sessions`、按 session id 的快照表与 `active_session_id`；新建标签创建独立 PTY，切换标签保留屏幕，关闭标签先从本地移除并向服务端发 `TerminalKill`（服务端进程结束，已退出记录保留供快照查询），活动标签关闭后回退到剩余最后一个；中心终端继续渲染当前活动会话，活动切换同步其 `ref_id`。调度器在任一会话运行时轮询全部运行中会话。`terminal` fixture 用双会话显示终端目录分组，`center-terminal` 标题栏显示活动会话名，四张相关 golden 已刷新。
- 多标签证据：`terminal` fixture 为双会话以显示终端目录，`center-terminal` 以标题栏显示活动会话名；`docs/parity/evidence/r4b-terminal-tabs-live.*`（两标签、最终活动标签显示 `adlo-tab-two`，`r4b-terminal-tabs-live-sessions.json` 记录两个运行中服务端会话分别输出 `adlo-tab-one`/`adlo-tab-two`）与 `r4b-terminal-close-live.*`（关闭标签后本地仅剩标签 0 并保留 `adlo-keep-one`，服务端第二会话 `running=false`、首会话仍运行）。Rune 74→75 项测试、契约 16 项、适配器 33 项与全量 check 通过；golden 保持 49（更新终端四张，无新增场景）。日志见 `r4b-tabs-*.log`。
- 旧版基线已完成采集（slot-2 `5537c38cc`、1280×800、docked 380、亮暗）：保存 `docs/parity/oracle/terminal-old-{light,dark}.png`、`terminal-old-styles-{light,dark}.json`、`terminal-old-layout.json`，以及中心终端 `center-terminal-old-{light,dark}.png`、`center-terminal-old-styles-{light,dark}.json`。实测右面板 `903,67,377,733`、上下文 `41.3125px`、终端目录 180px 与 28px 行、终端主管 `1083,108.3125,200,691.6875`；中心终端 `180,36,720,764`、31px 工具条、画布 `180,67,720,733`。旧版中心先显示终端类型/工作区选择卡，创建后记录为 `location:"center"` 标签而右目录只列非 center 标签；新版中心已实现创建前选择卡与返回入口页，但中心仍跟随右侧活动会话，独立 `location:"center"` 标签与目录分列仍待后续。
- 基线采集后已还原全部 93 个旧 localStorage 键并重载核对 `activeRightTool=changes`、`terminal.tabs=[]`、中心 launcher；旧 dev 已停止，`slot-2` 干净且无来自本工作树的终端/服务进程残留（`D:\Adlo` 安装版实例不属于本工作树）。
- 布局对齐段已完成：右侧视图改为 41px 上下文工具条 + 180px 终端目录 + 终端主管；工具条含目录折叠（整体导航开关）、Shell/工作区 split pill（主按钮新建、下拉切换）、均分/自由、自动布局、增加终端、自定义布局、更多。目录上下文头 34/33px、工作区组头 24px、会话行 28px，显示默认终端目录与当前/会话所属工作区组、会话数量与清理按钮；键 `{prefix}-navigator`/`{prefix}-tabs`/`{prefix}-tab-{i}`/`{prefix}-tab-close-{i}` 保留用于测试与脚本。Shell/工作区菜单为面板内浮层，选择后写入 `preferred_shell`/`preferred_workspace` 并关闭；新建会话的真实 `Effect::TerminalCreate` 发送所选 `shell` 与工作区 `root_path`（未选择时回退当前工作区/服务端默认 Shell）。初始 Windows 提供 `powershell`/`cmd`，非 Windows 提供 `bash`/`sh`；随后续段已改为真实检测的 powershell/pwsh/cmd 或 bash/pwsh/sh，WSL 检测仍未做；偏好已随后续持久化段写入 UI 状态。
- 中心视图改为 31px 工具条（均分/自由、自动布局、增加终端、自定义布局、更多），不显示右侧终端目录或旧顶栏标签；标题栏中心终端标签显示当前活动会话名（`PowerShell`/`PowerShell 2` 等）。均分/自由、自动布局、增加终端、自定义布局、更多与最大化当前明确禁用并带“后续切片”原因；结束会话通过终端区域右上角 22px 动作按钮（`{prefix}-kill`）。
- 本轮证据：`terminal`/`center-terminal` 四张 golden 刷新（总数仍 49）；Rune 75→78 项测试（新增选择器真实新建效果、菜单渲染/点击、清空全部会话与目录折叠测试）；契约 16 项、适配器 33 项与全量 check 通过（`r4b-layout-check.log`）。真实端到端 `r4b-terminal-shell-selector-live.*` 选择 `cmd` 后新建第二会话，`/pty/list` 返回 `powershell` 与 `cmd` 且 `cmd` 输出 `adlo-cmd-profile`；更新后的 `r4b-terminal-tabs-live.*`、`r4b-terminal-close-live.*`、`r4b-center-terminal-live.*` 重新通过。
- 目录分组交互段已完成：`TerminalUiState.collapsed_groups` 记录折叠组；组头提供 `{prefix}-group-toggle-{i}` 与 `{prefix}-group-new-{i}`，折叠时隐藏组内会话行但保留组头与数量。组内新建默认目录使用 `TerminalNewSessionInGroup(None)` 发送 `cwd: None`（不再回退当前工作区），工作区组使用 `Some(id)` 并写入 `preferred_workspace`、发送该工作区 `root_path`；点击组内新建会自动展开所在组。`terminal` fixture 新增折叠态 golden `terminal-groups-collapsed-light.png`（golden 49→50，基础亮暗图因组头箭头/+ 按钮刷新），Rune 78→79 项测试新增组内默认/工作区新建效果与折叠测试。
- 目录分组证据：`docs/parity/evidence/r4b-terminal-default-directory-live.*` 显示先折叠默认组，再点击组内 + 自动展开并创建第二个默认目录会话；`/pty/list` 返回两个运行中的 PowerShell 会话，第二个输出 `adlo-default-dir-ok`。全量 check 日志 `r4b-groups-check.log` 通过（79 Rune、33 适配器、16 真实契约、50 golden）。
- 偏好持久化段已完成：`ShellSnapshot` 新增 `terminal: TerminalPreferences`（`preferredShell`、`preferredWorkspace`、`navigatorCollapsed`、`collapsedGroups`），`persist_ui` 把终端偏好写入现有服务端 `UiState.shell`，不改协议/服务端存储格式；选择 Shell、选择工作区、目录整体折叠、分组折叠与组内绑定工作区新建均发出 `PersistUiState`。Bootstrap 恢复时先恢复 Shell 状态，再校验已保存 Shell 是否属于当前平台可用列表后应用到 `TerminalUiState`；不恢复真实 PTY 会话/屏幕，不伪造会话。Rune 79→80 项测试（新增 UI 状态快照序列化、Bootstrap 校验恢复与偏好字段断言），golden 保持 50，全量 `r4b-clean-check.log` 通过。另完成磁盘清理后的从零重建：删除 `adlo/target` 约 178,957 MB，E 盘可用 24.13→181.33 GB；`cargo build --workspace --all-targets --offline` 4m27s 成功，重建后 target 约 12,596 MB、E 盘可用 171.35 GB。
- 中心选择卡段已完成：入口页“打开终端”将 launcher 转为 `CenterTabKind::Terminal` 并设置 `center_chooser_open`，中心视图显示 360px 居中卡片（终端类型、绑定工作区、新建终端、右上返回入口页）；选择卡期间调度器不自动创建 PTY，创建前真实服务端会话数为 0。点击“新建终端”走既有真实 `TerminalCreate`（所选 Shell/工作区偏好），成功后关闭选择卡并绑定活动会话；返回入口页把中心终端标签转回 Launcher 但不销毁已有 PTY。标题栏在选择卡期间显示“新建终端”。新增 `center-terminal-chooser` 场景与亮暗 golden（`center-terminal-chooser-{light,dark}.png`，golden 50→52；fixture 离线时按钮明确禁用并显示真实服务端提示，在线创建由端到端验证）；Rune 80→81 项测试（选择卡、创建/返回、Scheduler 不提前创建等）。真实证据 `r4b-center-terminal-chooser-live.*` 显示在线选择卡且创建前 `/pty/list` 为 0；更新后的 `r4b-center-terminal-live.*` 通过入口→选择卡→新建→真实 PowerShell 输出 `adlo-center-pty-ok`。全量 `r4b-chooser-check.log` 通过（81 Rune、33 适配器、16 真实契约、52 golden）。
- Shell/profile 检测段已完成：`adlo-adapters::pty::available_shell_profiles` 通过 `PATH` 检测真实可用命令（Windows 依次 powershell/pwsh/cmd，Unix 依次 bash/pwsh/sh），新增 `GET /api/v1/pty/profiles`；Rune 新增 `Effect::TerminalProfiles` 与 Request/Loaded/Failed 状态（`available_profiles`、`profiles_loaded/loading/error`），终端工具或中心终端可视时由调度器预取，Shell 菜单只展示检测结果。检测失败/空列表显示明确提示并回退平台默认列表；已保存但当前不可用的 Shell 偏好自动回退并持久化。新增 `terminal-profile-menu` 场景与亮暗 golden（`terminal-profile-menu-{light,dark}.png`，golden 52→54）；Rune 81→83 项测试、适配器 33→34、真实契约 16→17，全量 `r4b-profiles-check.log` 通过（83 Rune、34 适配器、17 真实契约、54 golden）。真实端到端检测返回 `powershell,pwsh,cmd`，选择 `pwsh` 创建真实会话并输出 `adlo-pwsh-profile-ok`（`r4b-terminal-pwsh-profile-live.*`）；WSL 发行版/profile 仍未实现。
- 会话重命名/批量关闭段已完成：`TerminalUiState.session_titles` 保存自定义标题，`renaming_session_id`/`rename_input` 保存内联编辑态；`TerminalBeginRename`/`TerminalRenameSubmit`/`TerminalRenameCancel` 配合 `finish_terminal_rename` 在 Enter、失焦/切换标签、分组/偏好变化、关闭会话等路径提交 trim 后非空标题，空标题与 Escape 取消；关闭会话/清空全部同时清理标题。目录行编辑态使用 `{prefix}-rename-input`，支持 Enter 提交与 Escape 取消；非编辑行提供 `{prefix}-tab-rename-{i}` 重命名按钮与双击入口，进入编辑后由 `tx.focus`/`tx.select_all_text` 自动聚焦全选。新增 `terminal-rename` 场景与亮暗 golden（`terminal-rename-{light,dark}.png`，golden 54→56）；Rune 83→85 项测试（提交/去空白/取消/关闭清理与编辑态场景），全量 `r4b-rename-check.log` 通过（85 Rune、34 适配器、17 真实契约、56 golden）。真实端到端 `r4b-terminal-rename-live.*` 将第二个会话重命名为 `Build shell live`，切换后保留两个真实 PowerShell 会话。
- 尚未完成：共享注册表持久化/重连、独立 `location:"center"` 标签、WSL 发行版检测与 WSL profile、分屏布局、动态几何 resize 同步、复制粘贴/搜索/主题/滚动历史、完整 VT 渲染/WSL/图片/鼠标/选区，以及按基线完成其余视觉对齐与 F-14 收口。
