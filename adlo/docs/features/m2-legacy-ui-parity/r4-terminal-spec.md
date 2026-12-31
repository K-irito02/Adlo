# R4 终端与中心终端规格

## 目标

把右侧 Terminal 占位替换为真实 PTY 终端，并逐步对齐旧版终端面板与中心终端：真实 shell 会话、输入输出、窗口尺寸、profile/工作区选择、多标签与分屏、中心终端宿主、主题与可见性，以及旧版 CDP/截图/golden/契约证据。

## 旧版参考（只读）

- `frontend/src/app/features/terminal/`：`TerminalPanel.tsx`、`terminalPtyRuntime.ts`、`terminalSessionRegistry.ts`、`TerminalShellSelector.tsx`、`TerminalTabBar.tsx` 与 `renderer/`。
- `frontend/src/app/features/workspace-terminal/`：按工作区的终端树、菜单与标签。
- `frontend/src/shared/ipc/pty.ts`、`pty-ws.ts`、`terminal-protocol.ts`：`create/input/key/mouse/focus/paste/resize/theme/search/scroll/visibility/kill` 与渲染帧协议。
- 旧 Rust：`crates/pty`、`crates/server/src/pty_ws.rs`、`terminal_engine.rs`。新实现只按协议/行为重写，不复用整段旧代码。

## 切片与工单

### R4a 真实 PTY 与右侧单终端（`issues/17`，已完成）

- `adlo-adapters::pty`：基于缓存的 `rust-pty 0.6`（Windows ConPTY / Unix PTY）实现会话管理器；固定 shell profile（`powershell`/`pwsh`/`cmd`/`bash`/`sh`），会话 ID、真实输入、resize、kill、list 与屏幕快照。
- 内置有界 VT 屏幕子集：UTF-8 增量解码、光标移动、换行/回车/制表、滚动、清屏/清行、插入删除行列、私有模式 1049 清屏；暂不保留滚动历史、颜色/SGR 样式、鼠标/选区/搜索/图片。
- 服务端 HTTP：`POST /api/v1/pty/create`、`/input`、`/resize`、`/kill`，`GET /api/v1/pty/list`、`/snapshot?sessionId=`；会话由服务端全局管理器持有，错误显式返回（不支持 profile/不存在会话等）。
- Rune `features/terminal`：会话状态、输入框、Enter/发送、结束/新建、离线/启动中/已退出/错误态；终端工具激活时自动创建一次会话，150ms 轮询快照，失焦/隐藏时暂停轮询；不伪造终端输出。
- 证据：真实 PTY 适配器测试（echo 输入/输出、resize、kill）、真实服务端契约、Rune reducer/场景测试、`terminal-{light,dark}.png`（golden 47）与真实 `r4a-terminal-live.*`（PowerShell 命令输出 `adlo-rune-pty-ok`）。
- 明确限制：单会话、无旧版左侧终端目录/多标签/分屏、无中心终端、无 profile 选择器、无动态几何 resize 同步、无完整 VT 渲染/scrollback/复制粘贴/搜索/主题/WSL/会话重启恢复；由 R4b（`issues/18`）继续。

### R4b 多标签/分屏、profile/工作区与中心终端（`issues/18`，当前前沿）

- 共享 PTY 会话注册表：右面板与中心终端共享同一真实会话，切换工具/隐藏面板不销毁会话；多标签、分屏、焦点与动态尺寸同步。
- 旧版终端目录导航器（每工作区/独立终端）与 profile/workspace 选择器；入口页“打开终端”切换到真实终端标签。
- 中心终端中心标签宿主；动态 resize（按面板/分屏几何计算 cols/rows）；复制粘贴、搜索、主题与更完整 VT 渲染（颜色/选区/鼠标/图片/WebGL 或等效原生渲染）。
- 旧版 TerminalPanel CDP 基线采集与对齐；场景/golden/契约/真实端到端证据。
- 已交付首段：入口页“打开终端”启用，launcher 转中心终端标签；中心终端与右面板共享同一真实 PTY 会话/快照/输入；新增 `center-terminal` 场景与亮暗 golden（总计 49），真实端到端 `r4b-center-terminal-live.*` 通过；其余多标签/分屏/目录/profile/动态 resize/完整 VT/旧版基线仍在进行。
- 已交付多标签：Rune `TerminalUiState.sessions/snapshots/active_session_id` 支持多个真实 PTY（新建标签、切换保留屏幕、关闭标签触发结束并回退活动标签），中心终端共享当前活动会话；调度器轮询全部运行中会话。`terminal` 场景以双会话目录展示多标签，`center-terminal` 标题栏显示活动会话名，四张相关 golden 刷新（总计仍 49）；真实端到端 `r4b-terminal-tabs-live.*` 验证两个服务端会话独立输出，`r4b-terminal-close-live.*` 验证关闭标签结束对应 PTY；Rune 75 项测试通过。目录/profile/偏好/中心选择卡随后续段落完成；剩余分屏、动态 resize、完整 VT 与旧版基线细节。
- 已交付旧版基线：R4b 采集 `docs/parity/oracle/terminal-old-{light,dark}.png`/`terminal-old-styles-{light,dark}.json`/`terminal-old-layout.json` 与 `center-terminal-old-*`，旧实例 localStorage 已还原并停止。实测右终端 41.3125px 上下文、180px 终端目录、28px 目录行、200px 终端主管与 Shell/工作区选择、均分/自由、自动布局、增加终端、自定义布局、更多等控件；中心终端 31px 工具条、720px 画布和创建前选择卡。该基线随后驱动了右侧目录/工具栏、中心 31px 工具条与中心创建前选择卡对齐；独立中心标签等仍待后续。
- 已交付布局对齐段：右侧 41px 上下文工具条 + 180px 终端目录（34/33px 上下文头、24px 工作区组头、28px 会话行、按工作区/默认目录分组）；Shell/工作区选择器与浮层菜单驱动真实新建会话的 `shell`/`cwd`（Windows powershell/cmd，非 Windows bash/sh）；目录支持整体折叠、会话切换/关闭与清空全部会话。中心改为 31px 工具条、无目录、标题栏显示活动会话名；未实现的分屏/自动布局/增加终端/自定义布局/更多/最大化均禁用并给出后续切片原因。Rune 75→78 项测试、49 张 golden（刷新四张）与真实 `cmd` 选择器端到端通过；独立中心标签、WSL 检测与分屏等仍待后续（偏好、中心选择卡与 Shell 检测随后续段落完成）。
- 已交付目录分组交互：`collapsed_groups` 支持分组展开/折叠，组头保留计数与“在此新建终端”按钮；默认目录组新建发送独立 `cwd: None` 的真实 PTY，工作区组新建使用该工作区 `root_path` 并更新绑定的工作区偏好，新会话自动展开所在组。新增折叠态 golden `terminal-groups-collapsed-light.png`（49→50），Rune 78→79 项测试；真实端到端 `r4b-terminal-default-directory-live.*` 验证默认组折叠后点击 + 自动展开并创建第二个默认目录会话、输出 `adlo-default-dir-ok`。
- 已交付终端偏好持久化：`TerminalPreferences` 写入 `UiState.shell.terminal`，保存 `preferredShell`、`preferredWorkspace`、`navigatorCollapsed` 与 `collapsedGroups`；选择/折叠动作发出 `PersistUiState`，Bootstrap 恢复 Shell 后校验平台 Shell 列表并应用终端偏好。真实 PTY 会话/屏幕不跨重启恢复，不伪造会话。Rune 79→80 项测试、golden 保持 50；删除旧 `adlo/target` 约 178,957 MB 后从零全量构建 4m27s，重建后 target 约 12,596 MB、E 盘剩余 171.35 GB，全量 check 通过（`r4b-clean-check.log`）。
- 已交付中心创建前选择卡：入口 launcher 转中心终端标签后显示 360px 选择卡（终端类型、绑定工作区、新建终端、返回入口页）；选择卡期间不自动创建 PTY，点击新建才走真实 `TerminalCreate`，返回入口页不销毁已有会话。fixture 离线时创建按钮明确禁用并显示服务端提示，在线由端到端验证。新增 `center-terminal-chooser` 场景与亮暗 golden（50→52），Rune 80→81 项测试；真实证据 `r4b-center-terminal-chooser-live.*`（创建前服务端会话数为 0）与更新后的 `r4b-center-terminal-live.*`（入口→选择卡→新建→真实输出）通过；独立 `location:"center"` 标签仍待后续。
- 已交付 Shell 可用性检测：适配器按 `PATH` 检测真实可用 profile（Windows powershell/pwsh/cmd，Unix bash/pwsh/sh），服务端新增 `GET /api/v1/pty/profiles`；Rune 调度器在终端可视时预取，Selector 菜单只展示检测结果，失败/空列表回退平台默认并显示提示，不可用的已保存偏好自动回退并持久化。新增 `terminal-profile-menu` 场景与亮暗 golden（52→54）；Rune 81→83、适配器 33→34、真实契约 16→17 项测试，全量 `r4b-profiles-check.log` 通过。真实检测返回 `powershell,pwsh,cmd`，选择 `pwsh` 创建真实会话输出 `adlo-pwsh-profile-ok`；WSL 发行版/profile 随后续 WSL 段完成。
- 已交付会话重命名与批量关闭：`TerminalUiState.session_titles`/`renaming_session_id`/`rename_input` 保存标题与编辑态；双击目录行或点击 `{prefix}-tab-rename-{i}` 进入内联编辑并通过 `tx.focus`/`tx.select_all_text` 聚焦全选，Enter/失焦提交 trim 后的非空标题，空值/Escape 取消；清空全部关闭全部会话并清理标题。新增 `terminal-rename` 场景与 `terminal-rename-{light,dark}.png`（54→56），Rune 83→85 项测试，全量 `r4b-rename-check.log` 通过（85 Rune、34 适配器、17 真实契约、56 golden）；真实端到端 `r4b-terminal-rename-live.*` 重命名为 `Build shell live` 且保留两个真实会话。
- 已交付窗口动态尺寸同步：终端屏幕使用 Rune `on_layout` rect，扣除 8px 内边距后按 6.9×16px 单元计算 cols/rows 并夹紧 20..300/4..120；中心终端可视且在选择卡之外时优先采用中心屏幕，否则在右侧 Terminal 工具激活时采用右侧屏幕。`TerminalViewportResized` 在 reducer 中与活动会话当前尺寸及 pending 请求去重，发送 `Effect::TerminalResize` 调用既有 `/api/v1/pty/resize`；成功更新会话与快照尺寸并立即刷新，失败保留旧尺寸并显示 `terminal.resizeFailed`，切换/关闭/新建会话时重新同步活动会话。中心终端与右面板的测量断言覆盖优先级；Rune 85→86 项测试，golden 保持 56（静态布局不变），真实端到端 `r4b-terminal-resize-live.*` 显示 PowerShell 尺寸 `26x39`→`52x39` 且 `/pty/list` 的 PTY 尺寸为 `52x39`。
- 已交付 WSL 发行版/profile：`adlo-adapters::wsl::detect_wsl_distros` 执行 `wsl.exe --list --verbose`（5 秒超时、隐藏窗口、UTF-16LE/BOM/UTF-8 解码、`*` 默认、含空格名称、版本 u32、去重）；Windows 的 `available_shell_profiles` 在 PATH 内置 profile 后追加 `wsl:<distro>`，`shell_spec` 保留大小写并以 `wsl.exe --distribution <distro>` 启动；`/api/v1/pty/profiles` 经 `spawn_blocking` 返回真实检测结果，Rune 接受/显示/持久化 WSL 选择，菜单显示发行版名。新增 `wsl.rs` 3 项测试、PTY WSL profile 测试与 Rune WSL 测试；适配器 34→38、Rune 86→87、契约保持 17、golden 更新 `terminal-profile-menu-{light,dark}.png` 但保持 56；真实端到端 `r4b-wsl-profile-live.*` 检测 `wsl:Ubuntu-26.04` 并创建真实 WSL 会话输出 `adlo-wsl-profile-ok`。旧版手动注入设置、托管 launcher、失效发行版 guard 与配置名称本地化未实现，自动纳入菜单登记为有意差异。该自动纳入方案随后被显式检测与手动注入设置段取代。
- 已交付终端“更多”菜单：`TerminalDisplayPreferences`（字号默认 13/范围 10..24、窗格边界线默认开、活动高亮默认关）持久化到 `UiState.shell.terminal`；右侧与中心工具条打开互斥的 `{prefix}-more-menu`（边界线/活动高亮 toggle、增大/减小/重置字号、杀死进程），toggle 保持打开，遮罩/其它动作关闭。字号按 13 档既有的 11.5px 字体/6.9×16 单元格等比映射并立即重算网格同步真实 `/pty/resize`；活动高亮以终端主体 1px 内描边呈现，不参与布局；边界线当前单窗格无分割线，仅保留偏好并登记残差。杀死进程在在线时结束旧会话、清旧快照并立即以原 Shell/工作目录创建新 PTY，保留自定义标题与原位置，清空/关闭时的迟到创建会被丢弃并结束。Rune 87→92 项测试、适配器 38 项、真实契约 17 项、golden 56→58（新增 `terminal-more-menu-{light,dark}.png`，更多按钮启用刷新 10 张终端相关 golden）；真实端到端 `r4b-more-menu-live.*` 与 `r4b-more-menu-pty.json` 验证 `adlo-font-24x36`→`adlo-reset-26x39` 及新会话 `adlo-restart-ok`，全量 `r4b-more-check.log` 通过。
- 已交付标签右键菜单：非编辑态标签行右键打开 `{prefix}-tab-menu`，按点击指针以 `anchored_rect` 固定于窗口坐标（近边缘翻折/夹紧）并带 `{prefix}-tab-menu-scrim`；菜单含重命名（复用内联编辑并聚焦全选）、在中间区显示（单宿主共享会话模型下禁用并带独立 center 标签残差提示）、分隔线、删除（复用真实关闭流程）。非活动标签右键不切换当前活动会话，遮罩/其它终端菜单/重命名提交或取消/关闭清空会话收起菜单。新增 `terminal-tab-menu` 亮暗 golden（58→60）与场景 smoke；Rune 92→95 项测试覆盖指针定位、禁用项、非活动标签目标与删除、遮罩与互斥关闭。真实端到端 `r4b-tab-menu-live.*` 与服务端快照 `r4b-tab-menu-live-{sessions,snapshots}.json` 验证第二标签真实输出 `adlo-context-second`、重命名为 `Context rename live`、删除后旧 PTY `running=false` 且保留会话仍含真实输出；全量 `r4b-tab-menu-check.log` 通过（95 Rune、38 适配器、17 真实契约、60 golden）。
- 已交付终端滚动历史：`TerminalScreen` 将滚出屏幕顶部的行去尾空格后保留最多 5000 行（`SCROLLBACK_LINES`），清屏与 resize 保留历史（不重排历史行）；`TerminalSnapshot.scrollback` 默认空以兼容旧 peer，Rune 在实时屏幕前渲染历史并采用 `stick_bottom`，用户可滚轮上滚查看、回到底部继续跟随。新增 `terminal-scrollback` 离线场景与脚本截图、适配器 39 项与 Rune 96 项测试（golden 保持 60）；真实端到端 `r4b-scrollback-live.*`/`r4b-scrollback-snapshot.json` 验证 60 行 PowerShell 输出产生 30 行服务端历史并可在 Rune 上滚查看 `adlo-1` 等行；全量 `r4b-scrollback-check.log` 通过。复制粘贴、完整 ANSI 与历史行 resize 重排仍待后续。
- 已交付终端搜索：`find_line_matches` 做大小写不敏感的 Unicode 非重叠匹配，`search_snapshot` 覆盖 `scrollback` 与当前屏幕；右侧/中心互斥的搜索条实时显示 `当前/总数`（无匹配 `0/0`），`Cmd/Ctrl+Alt+F` 打开并聚焦搜索框，Enter/Shift+Enter 环绕导航并滚动到匹配行，Escape 关闭并回焦终端输入，逐行高亮不修改真实 PTY 快照或输出。旧版搜索条经 slot-2 dev + CDP 复核仅为输入框+计数（无上/下/关闭图标），基线存 `terminal-search-old-{light,dark}.png` 与 `terminal-search-old-styles-{light,dark}.json`；Rune 已对齐 UI `12px`/输入高 `18px`、`11px` 右对齐等宽数字计数、`tokens.bg` 背景、无阴影与 1px 边框/6px 圆角，搜索条实测高 `28px`。新增 `terminal-search` 场景与亮暗 golden（60→62，基线对齐后刷新），Rune 96→99 项测试覆盖匹配/索引/导航/环绕/无匹配/宿主快捷键与互斥；真实端到端 `r4b-terminal-search-live.*` 记录 PowerShell `adlo-search-1..60` 输出后搜索结果 `3/11`、服务端 `scrollback=30`/屏幕 39 行与 `adlo-search-50/51` 高亮定位；全量 `r9-search-baseline-check.log` 通过（99 Rune、39 适配器、17 真实契约、62 golden）。复制粘贴/主题、完整 ANSI、旧版搜索高亮像素细节与历史行 resize 重排仍待后续。
- 已交付 WSL 显式检测与终端设置托管：`WslDistroInfo`/`WslDetectionResult` 协议与 `POST /api/v1/pty/wsl-detect` 暴露显式检测（`wsl --list --verbose` 分组按发行版名合并，取首行版本与默认标记、重复项计数）；`/pty/profiles` 只返回内置 Shell，不再自动加入 WSL。Rune 新增 `InjectedWslProfile`（`name`/`version`/`status`/`inMenus`）与 `WslDetectionView`，持久化 `wslInjectedProfiles` 与 `wslDetection`；设置 Terminal 组新增 WSL 发行版页（检测卡、重置/检测/重试、结果与失效行、默认/重复徽标、注入开关与移除），全部文案随中英文 i18n 本地化，布局/颜色/行高/徽标/开关按旧版 slot-2 CDP 基线（160px 设置导航、280px 内容地板、262×37 行）。设置检测只更新检测态与失效状态，不自动启用菜单；用户切换注入开关才改变 `inMenus`。右侧 Shell 菜单与中心新建选择器共用 `profile_ids`，`inMenus` 条目才显示，移除/关闭注入会清理当前偏好与绑定引用并持久化。选择、打开/新建与重启失效 profile 时重新探测真实 WSL 列表：缺失或不可用时以 Warning toast 提示、更新/移除失效条目并禁用菜单项，不回退 PowerShell，旧会话保持原样；`terminal settings` 中的「重置」清空检测/注入与 WSL 偏好。Rune 99→103、适配器 39→40、真实契约 17→18、golden 62→66（新增 `settings-terminal-wsl-{light,dark}.png` 与 `settings-terminal-wsl-empty-{light,dark}.png`）；真实端到端 `r4b-wsl-settings-live.*` 记录 `Ubuntu-26.04` 检测/注入真实设置行，`r4b-wsl-profile-live.*` 记录 PowerShell 与 `wsl:Ubuntu-26.04` 双运行会话及 `adlo-wsl-profile-ok` 输出；全量 `r4b-wsl-settings-check.log` 通过。侧栏“默认为终端”launcher 入口尚未移植，guard 提示保留旧版三入口文案但当前实际生效面为右侧 Shell 菜单和中心新建终端选择器，登记为有意差异。

## 状态与边界

- 会话归 `adlo-adapters::pty`/`adlo-server` 拥有；Rune 只保存 UI 状态（会话列表、按会话快照、活动会话、输入/错误与新建偏好），新建偏好通过 `UiState.shell.terminal` 持久化但不持久化真实会话，不本地模拟 PTY。`wasm` 端无原生 PTY 时明确离线/不可用。
- 终端工具与 Files/Changes/Settings 一样由右侧单工具宿主承载；后续中心终端复用共享注册表，不建立第二套 PTY。
- 禁止自动执行外部/网络命令；PTY 只运行用户在当前工作目录/默认 shell 中显式输入的会话，测试使用临时/受控命令并及时 kill。

## 测试与证据

- 适配器：VT 子集解析、真实 PTY echo/resize/kill、无效 profile/不存在会话。
- 服务端契约：真实 `adlo-server` 进程、真实 shell、输入→快照轮询→resize→list→kill；无伪造成功。
- Rune：reducer/Effect 状态机、输入失败恢复、忙碌/结束/新建/清空、Shell 与工作区偏好、目录折叠、会话重命名/批量关闭、窗口尺寸测量/去重/失败恢复、更多菜单字号/显示偏好/重启与竞态、标签右键菜单定位/禁用项/关闭流程、UI 状态持久化/恢复、WSL 显式检测/注入/失效 guard 与本地化设置、场景 smoke 与亮暗 golden；真实端到端脚本验证实际 PTY 输出、动态 resize、更多菜单、标签右键与真实 WSL 设置/会话流程。
- 旧版基线：R4b 已采集 TerminalPanel/中心终端/WSL 设置 CDP 亮暗截图、computed style 与 DOM 几何，见 `docs/parity/oracle/README.md`；新版已按基线实现右侧终端目录/上下文工具条/Shell 与工作区选择、分组折叠/组内新建、偏好持久化、Shell 可用性检测与动态菜单、WSL 显式检测/手动注入/失效 guard 与本地化设置、中心 31px 工具条与创建前选择卡，但独立中心标签、分屏等仍未对齐，不声称已收口。
