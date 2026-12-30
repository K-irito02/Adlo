# adlo-rune

构建/暂存入口：`node adlo/scripts/build-rune.mjs [--profile debug|release] [--out <dir>]`（或 `pnpm --dir adlo run rune:build[:release]`），会同时构建并暂存 `adlo-rune` 与 SMTC 辅助进程 `adlo-media-session`。发布暂存：`node adlo/scripts/package-rune.mjs [--profile release] [--out <dir>]`（`rune:package[:release]`）会构建/复制 `adl-server`、`adlo-rune`、`adlo-media-session`、`adlo-pdf-render`、共享资源 `adlo/resources/` 与根级 `ghostty-vt.dll`（置于 `adl-server.exe` 同目录）并生成 `rune-manifest.json`；`node adlo/scripts/package-rune-nsis.mjs --package <dir> [--build]` 基于该目录生成独立 NSIS 安装器脚本并可调用 `makensis` 构建安装包；`node adlo/scripts/rune-manifest.mjs --version <v> --installer <setup.exe> --signature <b64|@file> [--host both|gitee|github]` 生成双源 `latest.json` 与 `.sha256`；`node adlo/scripts/rune-verify-signature.mjs --installer <setup.exe> --signature <file|base64>` 用 `rune.conf.json` 公钥验签（Ed/ED + global signature）；`node adlo/scripts/rune-sign.mjs --installer <setup.exe> --seed <b64|@file> --version <v>` 生成 minisign 签名 `<setup.exe>.sig`（与 `rune:manifest` 的 `--signature @<setup.exe>.sig` 对接）；`node adlo/scripts/rune-release.mjs --version <v> --installer <setup.exe> --seed <b64|@file>` 一键完成签名、公钥回验并生成双源 `latest.json`、`.sig`、`.sha256` 与 `rune-release.json`。

Adlo Rune 壳（全面 Rune 迁移后的桌面/Web 同源实现）：同一份 `src/lib.rs` 同时面向桌面与
`wasm32`，通过 `ADL_SERVER_URL`（或 `ADL_SERVER_PORT`）连接本地 `adl-server`，使用
`/health`、`/env/status`、`/env/install`、`/env/recheck`、`/env/select-source`
以及 `/dsh/source-status`、`/opencode/source-status`：

- **壳布局（壳基座）**：标题栏（汉堡菜单 / 中心标签条 / 拖拽车道 / 添加工作区 / 左右+双侧面板切换 /
  Rune 原生窗口控件）+ 左侧栏（剪贴板历史、系统监控槽位）+ 中心区（统一入口页三入口：deepseek
  harness / 浏览器 / 终端；Launcher / 终端 / 浏览器中心标签）+ 右侧工具面板（文件 / 变更 / 浏览器 /
  终端 / 插件 / 设置）+ 底部状态栏（adl-server 连接状态、刷新、错误与浮层通知）。
- **主题与 i18n**：`theme.rs` 维护 Rune 壳的亮/暗语义 token（与设计系统基线同值）；
  `i18n_catalog.rs` 由 `node adlo/scripts/gen-rune-i18n.mjs` 从 Rune 自有源
  `rune-app/i18n/catalog.json` 生成（`--check` 校验漂移），`i18n::tr_live` / `translate` 按当前语言查词；
  动态用户数据走 `dynamic_text`，不参与翻译。
- **快捷键**：`commands.rs` 定义默认命令注册表与键位（`mod+n/o`、
  `mod+shift+comma/e/g/b/x/`、`mod+shift+plus`、`mod+-`、`mod+0`、`mod+s`），`App::on_key_capture` 分派；
  文本输入优先，不吞普通字符。
- **设置导航**：侧栏搜索框过滤 12 组（标签/id 子串，支持清除/空态）、general 重置偏好按钮；12 组设置均已有内容（environment 环境基础依赖诊断（就绪计数聚合条 `env-aggregate-ready`）/来源模式切换/单项刷新/恢复默认（`settings-env-reset-defaults`，来源回 auto 且清空自定义路径、不卸载）/卸载/自定义路径/任务进度；general 主题/语言与偏好持久化；shortcuts 快捷键清单；workspace 列表；storage 数据根；browser CEF 状态；terminal 默认壳/布局、默认终端 profile（`settings-terminal-default-profile`）、WSL 发行版手动检测（`/env/wsl-detect`）、注入/移除 WSL profile（`terminal-wsl-toggle-*`/`terminal-wsl-remove-*`/`terminal-wsl-reset`，检测后自动把缺失的 active 条目标记 deleted），注入项随会话文件持久化并进入终端壳选择器（`wsl:<发行版>` 透传给后端）；network 来源状态；openMethod 中间/面板打开方式与偏好保存 + Browser 页 Agent 链接拦截开关；dsh/opencode 版本管理与下载源/运行态；about 应用信息与刷新）。
- **编辑器 / 差异 / 预览**：多标签 `TextEdit` 编辑器（保存 `mod+s` → `/workspace/update-file`、脏标记、
  自动换行/行号/查找栏、大纲面板）、Markdown 轻量预览切换；Changes 点击变更节点打开 diff（`/workspace/change-preview`，
  并排/内联切换、刷新）；媒体预览（`/workspace/media` 流读取：PNG/SVG 解码，桌面端 JPEG/GIF/WebP 经 Rune `decode_rgba_scaled` 解码为像素内联显示，PDF/音频/视频/Office 展示类型与字节元数据）；语法高亮预览与括号折叠（`editor-toggle-highlight`，`rune::rich` 彩色 token + `{}`/`[]` 折叠按钮）；补丁审查（Changes 面板底部：`/patch/:id` 加载补丁集、逐 hunk 接受/拒绝/待定、应用/回滚）；PDF（版本+页数元数据）、WAV（采样率/声道/位深/时长）、MP3（ID3v1 标题/艺人）元数据摘要、Office 内容文本提取（docx/xlsx/pptx 经 zip 读取 XML 去标签摘要）；音频/视频内联播放（启用 Rune `media` + `windows-media`：内存字节经 `MediaStream::from_bytes` 建 `Player`，`media-play-toggle`/`media-time` 播放暂停与进度、视频经 `media-video` 元素 `video(player, Fit)` 渲染；浏览器模式明确提示暂不支持）；PDF 光栅化（`adlo-pdf-render` 辅助进程用 Windows `Windows.Data.Pdf` 渲染指定页为 PNG，Rune 侧经 `png_rgba_bytes` 解码并异步加载首帧；`media-pdf-controls`/`media-pdf-prev`/`media-pdf-page`/`media-pdf-next` 翻页，`media-pdf-loading`/`media-pdf-error` 状态；浏览器模式仅展示元数据摘要）。
- **浏览器**：在既有 CEF local socket 面板（CPU 帧/地址栏/前进后退刷新/下载/书签/历史/站点规则/CDP 账本）之上新增停止加载、缩放步进/重置、静音切换、书签移除、站点规则移除，以及多标签池（标签条/新建/关闭/切换/`focus_tab`，帧按活动标签过滤）、Profile/UDF 三模式切换（共享/独立/静默独立 profile 目录）、下载区清空/按源 URL 重下/移除及失败状态展示、书签 HTML 导入导出、DevTools inspect 开关、清理站点/清理全部站点数据、agent 站点规则快捷允许/拒绝与切换、CDP 账本刷新与任意 `cdp_call` 方法/参数执行（结果摘要展示）、页面截图（`browser-screenshot` 及每标签 `browser-tab-screenshot-{id}` 经 CDP `Page.captureScreenshot` 取 PNG，可对后台标签按 `tab_id` 截图并内联预览/关闭）、站点 favicon（解析引擎 `tab_update.favicon` 并在面板展示加载状态）。
- **周边功能**：剪贴板历史浮层（`/clipboard/list|write|remove|clear`，写回/移除/清空/刷新）、系统监控浮层（`/sysmon/snapshot`，CPU/内存/Swap/运行时长/Top 进程/磁盘/网络）、插件工具面板（`/plugin/list|status|uninstall`，启用/禁用/停止/卸载/刷新）；左栏两张卡片可点击打开对应浮层；插件面板含内容脚本判定（`/plugin/content-scripts` 按当前活动标签 URL 批量判定）与经 CDP `Runtime.evaluate` 注入。Git 可视化（Changes 工具栏切换，`/workspace/git-vis/{commit-stats,branch-graph,code-evolution,contributor-modules,file-hotspots,first-commit-year}`，分支图谱/最近提交/代码演进/贡献者模块/文件热点/汇总）与关于页 `/app/info`（版本/运行时/WebView/日志目录/刷新）；主题/语言/打开方式/Agent 链接拦截偏好通过 `/app/preferences` 持久化并在首次加载 `/app/info` 时回填；默认浏览器接管（settings Browser 页：Windows `reg.exe` 探测 http/https/.html 接管状态、注册候选 ProgID 并打开默认应用设置）；系统媒体会话（`adlo-media-session` 辅助进程承载 WinRT SMTC 会话，Rune 侧经 stdin/stdout JSON 更新播放卡片/清除/读取按钮回调，settings Browser 页可触发验证）。应用更新（独立配置 `rune.conf.json` 提供版本/更新源/minisign 公钥；`update.rs` 拉取 Gitee/GitHub `latest.json` 解析版本/说明/平台 URL/signature 并 semver 比较；About 页 `about-check-update`/`about-download-update`/`about-install-update`：下载后经 minisign 校验并原子暂存到 `<data_root>/updates`，校验失败清理；安装启动暂存 NSIS 安装器 `/P /UPDATE /R /ARGS` 并传版本环境变量，失败写 `<log_dir>/update-install-failure.log` 诊断块；启动 AppInfo 到达后自动探测暂存更新并展示可安装状态；下载按 64 KiB 流式读取，About 页显示进度与取消按钮）。
- **设置搜索**：搜索框除过滤设置组外展示项级结果（`settings-search-results`），点击切换对应设置组、滚动至目标控件并高亮（`settings_highlight`）。
- **Harness 版本管理**：DSH/OpenCode 设置组显示版本状态（当前/已装/最新/更新提示/预发布）、官方版本目录（稳定/预发布一键安装）、版本任务进度与取消、指定版本安装、更新/重装/切换/卸载；来源偏好 auto/system/host 切换、DSH 启动/重启（`/dsh/open`、`/dsh/restart`，展示就绪 URL 或端口占用进程；浏览器地址栏输入 loopback:3080 且非 `/api` 路径时自动走 `/dsh/open` 取 `?token=` 真实入口并导航）、系统安装与运行中状态（托管/外部/版本）、registry/镜像/代理生效提示、镜像保存、下载源 URL 连通性测试（可达/延迟/错误分类）、OpenCode 独立会话库开关；走 `/dsh/*` 与 `/opencode/*` 真实路由。3080 被占用时弹全局确认框（列出占用进程；确认后以 `force=true` 重试 `/dsh/open` 结束占用并重启，取消则关闭）；终端可用性与完整环境诊断待续。
- **终端**：持久化会话恢复（`rune-terminal-session.json` 保存 layout/壳/pane cwd，启动首次 Probe 后恢复）、多标签/多 pane（`TerminalManager`）与镜像/分屏布局（Single/SplitV/SplitH）、壳选择
  （Default/PowerShell/cmd/Bash/WSL）+ 工作区 cwd 随 `/pty` create 下发、标签关闭/新建、菜单弹出层、
  查找过滤+计数、每 pane 标题/状态/尺寸/帧数/cwd、100×30 resize、重连、全彩色单元格渲染（解析渲染帧每格 fg/bg/下划线/选中、光标位置/样式/颜色与行选区范围，`rune::rich` 彩色行 + 光标反色 + 选区高亮 + 搜索高亮，无单元格时回退文本行；Kitty 图片帧解码 RGB/RGBA/Gray 并按 placement 渲染预览）与末 200 行；wasm 显式降级提示。
- **工作区与文件**：多工作区侧栏/文件树（`/workspace/tree-children` 按目录懒加载、展开/收起、错误与加载态）、
  打开/创建/添加/移出/上移下移工作区（`/workspace/open|add`、`/sidebar/remove|reorder`）、文件新建/重命名/删除
  （`/workspace/file|folder|rename|delete`）、文件读取与大纲（`/workspace/read|outline`）、内容/文件名检索
  （`/workspace/search`、`/workspace/search-file-names`，支持加载更多）、多工作区 Git 变更列表（`/workspace/git/status`）、
  文件预览中心标签 + 大纲面板、对话框与浮层通知；native 后台队列按序执行工作区操作，`/ws/workspace` watcher
  事件（`files-changed`/重连 overflow）自动触发刷新；wasm 端显式降级（桌面模式可用提示）。

- **首启运行准备**：固定顺序 `node → git → bash → cef → dsh → opencode`；
  node/git/cef 由宿主托管安装（`/env/install` + 轮询 `/env/status`），bash 在宿主 Git 就绪后验证，
  dsh/opencode 从 source-status 检测系统/宿主已装；完成后可钉定宿主来源。
- **设置 · 环境 → 基础依赖**：展示六项依赖状态/版本/路径；CEF 行为只读（无来源下拉/安装/卸载/自定义路径），
  保留每行刷新（`/env/recheck`）与全量重新检测。
- **文件与变更**：读取 `/workspace/current`、`/workspace/tree`、`/workspace/git/status`，
  展示当前工作区文件树（扁平限深/限数）与 Git 分支 + staged/unstaged/untracked/conflicts 变更列表，
  支持刷新。
- **终端**：native 通过 `/pty` WebSocket 连接 `adl-server`（`create` → `created`、二进制渲染帧
  `WIRE_RENDER_FRAME` 解码为屏幕行、`input` 发送回车输入、`resize` 尺寸调整、断线自动 1s 重连与手动重连）；
  输入框使用 Rune `TextEdit`，自带 IME 组合输入；wasm 端显示「Web 端终端待接入」占位。
- **浏览器**：native 通过本地 socket（`ADLO_BROWSER_ENGINE_SOCKET`，默认临时目录
  `adlo-browser-engine.sock`）连接 `adl-browser-engine --listen`，发送 `hello`（`extensions: true`、
  `software_frames: true`）与 `open_tab`（初始 URL 取 `ADLO_BROWSER_URL`）；消费 `cpu_frame`
  （base64 BGRA 转 RGBA `Pixels` 并通过 `El::pixels_fit` 绘制）、`tab_update`（含标题、加载状态、
  `can_go_back` / `can_go_forward`）、扩展事件、下载事件（按 id 去重更新状态/字节数/路径/错误）与错误。
  引擎侧 D3D11 加速帧经 staging 回读后也作为 `cpu_frame` 发送；`shared_frame` 仅保留线协议变体与
  Rune 消费兼容，当前无生产者。地址栏可发送 `navigate`，`browser-back` / `browser-forward` /
  `browser-reload` 发送后退/前进/刷新；连接后自动请求并展示书签（`browser-bookmarks`/`browser-bookmark-*`）、
  历史（`browser-history`/`browser-history-*`）、站点规则（`browser-site-rules`/`browser-site-rule-*`）
  与 CDP 账本摘要（`browser-cdp`），`browser-add-bookmark` 收藏当前页、`browser-clear-history`
  清空历史；断线自动 1s 重连。
- **无头场景**：`--scene shell`（壳基座默认态：中心入口页 + 文件工具）、`--scene ready`（壳 + 设置环境就绪态）、`--scene workspace`（壳 + 文件工具）、`--scene terminal`（中心终端）、`--scene browser`（中心浏览器）、`--scene wizard`（首启向导浮层）、`--scene error`（连接失败状态栏）。
- 依赖钉版：`rune = { git = "https://github.com/anomalyco/rune", rev = "5696bba4" }`（Rune 为 MIT 许可）；
  启用 `icons`/`svg`/`virtual-list` 供壳内联 SVG 图标与后续列表切片使用。
- 决策记录：ADR 0071（Rune 壳）、0072（CEF OSR 引擎与发布链）、0073（CEF 环境依赖）、0074（全面 Rune 迁移）。
- 桌面运行：`pnpm --dir adlo run dev`（隔离 `adl-server` + `adlo-rune`），或直接 `cargo run -p adlo-rune`（需要 `ADL_SERVER_URL` 或 `ADL_SERVER_PORT`）。
- 浏览器预览：`pnpm --dir adlo run dev:web`（构建 wasm32 并启动隔离 `adl-server` + loopback 预览，打印 `[rune-dev] web=`；需要 `wasm32-unknown-unknown` 与匹配 `adlo/Cargo.lock` 的 `wasm-bindgen-cli`）；双端同时用 `dev:both`。预览服务器把本次 server URL 注入 `window.__ADL_SERVER_URL__`，wasm 端按该全局解析 `adl-server` 地址。
- 日志参数：`dev` / `dev:web` / `dev:both` 支持 `--log-level` / `--log-mode` / `--terminal-log-mode` / `--debug-log-mode` / `--perf-telemetry` / `--log-dir` / `--keep-logs`；每次运行独立数据根与端口，日志默认在 `<runDir>/logs/` 并 tee 到 `adl-server.log` / `adlo-rune.log` / `web-preview.log` / `build.log` / `dev.log`。
- 无头验证：`adlo-rune --tree tree.json --scene wizard`、`adlo-rune --snap snap.png --scene ready --settle`；
  真实服务器：`ADL_SERVER_URL=http://127.0.0.1:<port> adlo-rune --realtime --script script.json --duration 2.5 --tree tree.json`。
- Web 编译检查：`cargo check -p adlo-rune --target wasm32-unknown-unknown`（安装/来源写入在 Web 端暂不支持）。
