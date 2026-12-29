# 架构决策记录（ADR）

按域分组的索引。新决策在 `docs/adr/` 用下一个编号新建，并在本表登记一行；被推翻的决策改 `Status` 并在此标「已废弃」。

## 工作区、文件变更与编辑器

- [0003 只监听当前工作区，焦点回归补刷兜底](./0003-watch-current-workspace-only.md) — **已废弃**，由 0018 取代
- [0015 本地 Git 初始化必须显式指定工作区路径](./0015-local-git-init-explicit-workspace.md) — 只创建本地 `.git`，不联网
- [0016 编辑器存盘分离草稿 / 已保存版本 / 外部版本](./0016-editor-save-pipeline-boundary.md) — 自写回声不触发冲突
- [0018 为所有已添加工作区各建监听根](./0018-multi-root-workspace-watchers.md) — 批次携带批次归属，按根刷新；监听忽略目录范围由 0056 修订
- [0019 git 元数据通道：只改 `.git` 的操作也唤起刷新](./0019-git-metadata-watchers.md) — 多根盲区：gitdir/commondir 双监听，前端按 `.git/` 前缀只刷 git 快照
- [0056 文件树全量展示与检索忽略分层](./0056-full-file-tree-and-layered-search-ignore.md) — 文件树不隐藏目录；2026-12-27 修订：按目录懒加载、无全局节点预算、展开全部仅第一层、文件名检索走后端；检索按工作区手动名单/`.gitignore`/内置保护分层；`node_modules` 内符号链接不展开副本
- [0064 右侧面板导航模式内容首次激活后保活](./0064-keep-right-panel-navigator-mode-panes-mounted.md) — 四面板模式容器首次激活挂载、之后显隐切换；排序合并与 DnD 路径解析按需，避免大工作区切回重算
- [0065 右侧编辑器关闭引号自动配对](./0065-editor-quotes-not-auto-paired.md) — 文件/变更面板编辑器保留 `()`/`[]`/`{}` 自动配对，`"` 与 `'` 一次按键只输入一个字符

## 环境、Harness 与依赖

- [0004 Harness 版本管理收敛为通用层](./0004-harness-provisioning-without-bundling.md) — 取消安装包内置版本
- [0005 宿主托管 CLI 通过终端 PATH 注入生效](./0005-terminal-path-injection-for-hosted-cli.md)
- [0008 版本管理只保留单卡单行集合](./0008-version-card-single-row-set.md)
- [0010 宿主托管 OpenCode CLI 使用独立会话数据库](./0010-hosted-opencode-database-isolation.md)
- [0011 OpenCode CLI 2.x 与 1.x 共用一套版本管理 UI](./0011-opencode-2x-package-line.md)
- [0012 环境依赖通过进程级 PATH 注入生效](./0012-env-dependency-path-injection.md)
- [0042 版本操作跨设置组存活；检查更新徽章双通道、提示单通道](./0042-harness-version-session-and-update-notice.md) — 状态按 opsKey 持久；最新预发布取桶首；提示按时间线择一、徽章并存；失败行内原因
- [0063 环境依赖安装候选源测速排序与流式下载进度](./0063-environment-installer-source-probe-and-streaming-progress.md) — Node/Git 安装前并发 128 KiB Range 探测（4 s 超时）按实测耗时排序候选源；共享逐源尝试与错误归类；下载流式上报 `Installing 1..=89%`（未知长度保持 1% 且 `done` 递增）、`Finalizing 90% → 95%`
- [0070 DSH 手动重启三入口共用确认框，运行态只显示真实探测结果](./0070-dsh-manual-restart-and-runtime-state.md) — 三入口先确认后重启；OpenCode 不做；401 只匹配 0.2.3+ host gate
- [0073 CEF 作为环境基础依赖](./0073-cef-as-env-base-dependency.md) — 首启按 node→git→bash→cef→dsh→opencode 安装宿主托管，失败不阻塞；设置只读行保留刷新/诊断/runbook

## 网络与来源

- [0006 自动检测代理不可达时静默改走直连](./0006-proxy-auto-silent-direct-fallback.md) — 自定义代理不回退
- [0007 设置项始终显示偏好，解析结果与可用性分列](./0007-auto-preference-vs-resolved-source.md)

## 设置与刷新

- [0009 设置刷新按行/块限定作用域，环境按依赖重检](./0009-settings-refresh-scope-and-recheck.md)

## 剪贴板与保留策略

- [0034 剪贴板历史保留 500 条，启动与入库时淘汰最旧条目](./0034-clipboard-history-retention-cap.md) — 上限与读取窗口同源；文件随条目删除；裁剪失败不回滚新条目
- [0041 图片与视频缩放的 100% 定为适应窗口](./0041-image-zoom-baseline-is-fit-to-window.md) — **部分已被 0050 取代**（放大查看改按实际像素；中心媒体预览仍适用）；锚定/钳制共用 `zoomPanMath`
- [0050 剪贴板放大查看的 100% 定为图片实际像素](./0050-clipboard-viewer-actual-pixel-baseline.md) — 按原生像素 × 缩放排版；适应窗口 = fit；超大图下限放宽到 fit

## 浏览器与预览

- [0001 浏览器 WebView 的 UDF 拓扑（默认共享，可回退隔离）](./0001-browser-udf-isolation.md) — 2026-12-21 修订：共享默认 UDF 主题改每 WebView CDP，独立 UDF 保留原生同步 Profile
- [0002 文件预览用无文字扫光占位并按文件身份缓存](./0002-preview-loading-and-cache.md)
- [0017 书签为独立实体，导入导出保留来源标签弱引用](./0017-bookmark-transfer-and-identity.md) — 书签条目与活标签页解耦
- [0020 网站图标以共享镜像为真源，书签图标快照只播种不落持久层](./0020-site-icon-mirror-and-bookmark-snapshot.md) — 快照不写持久层，真实图标可覆盖；被动行首字母占位
- [0021 站点元数据失败墓碑持久化 + 请求键别名回写](./0021-site-meta-failure-tombstone-and-alias-backfill.md) — 失败不再零缓存；重定向站点请求键别名回写；标题-only 条目仍补抓（2026-11-19 修订）；2026-12-19 修订决定 3：成功条目 1200 条 / 16 MiB、墓碑 1800 条 / 90 天上限（替代无上限口径）
- [0022 本地文件按可信文档打开，WebView2 环境参数全应用一致](./0022-local-file-trust-and-webview2-environment.md) — 同 UDF 参数逐字一致，可渲染扩展白名单；2026-12-25 修订：参数串单源 `webview2_args.rs`、启动先写 `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS`
- [0023 智能体文件链接的未知工作区：内存隐藏工作区（superseded）](./0023-agent-link-unknown-workspace-registration.md) — 原「登记为已添加工作区」已由同日修订取代：不登记侧栏、内存隐藏根、保存前读盘比对
- [0024 智能体站点规则合并：站点优先、同 id 替换、停用只作用全局](./0024-agent-site-rule-merge-order.md) — 规则顺序有语义；停用站点规则不回退全局同 id；命中需可解析目标
- [0025 内部拖拽使用 Pointer Events，保留 Tauri 原生文件拖入](./0025-pointer-events-for-internal-drag.md) — HTML5 DnD 与 `dragDropEnabled` 互斥；内部拖拽走 pointer，原生文件拖入保留
- [0036 着陆页视频背景：单一解码 + canvas 镜像](./0036-background-video-shared-stage.md) — 一份主视频负责进度/音频，各 surface 画 canvas；隐藏继续播但静音；素材走 asset 协议 / IndexedDB
- [0037 Windows 原生文件拖入：自有 OLE IDropTarget 单通道](./0037-windows-native-file-drop-ole-target.md) — wry 回调/WM_DROPFILES 均不可用；接管 target 后以 `adl:file-drop` 为唯一入口，RunEvent 仅兜底
- [0029 文件导航树拖拽只作用于文件面板；目录顺序存前端偏好，跨区操作走独立 IPC](./0029-file-navigator-drag-scope-and-child-order.md) — 变更面板不支持拖拽；顺序按工作区路径存偏好；跨区复制拒绝冲突
- [0030 无上游推送：后端保留自动建立上游，前端必须先预检且绝不自动提交](./0030-push-preflight-without-upstream.md) — 脏/无上游合并确认；提交成功续推；失败错误卡重试；忙碌互斥
- [0031 页面内新窗口请求跟随发起标签的宿主落地](./0031-browser-new-window-follows-source-tab.md) — 事件带 `tabId`；中心来源开中心标签，面板来源开面板标签
- [0032 搜索引擎首次启动静默自动选择，手动选择后不再覆盖](./0032-search-engine-auto-selection-on-first-run.md) — `no-cors` 探测；首启静默；手动后不覆盖
- [0033 站点元数据改为按需补齐，显式刷新分两段抓取](./0033-on-demand-site-metadata-and-explicit-refresh.md) — 启动零预取；被动条目限速轻量读取；显式刷新先取图标再渲染取标题；静态标题不写回
- [0043 浏览器子 WebView 的 `target=_blank` 由应用内新标签接管](./0043-browser-subwebview-blank-links-own-the-tab.md) — 跳过 shell 插件的自动外开处理器；智能体拦截只作用于站点正文
- [0035 DSH 端口占用先确认，断连自动恢复并提示](./0035-dsh-port-conflict-confirm-and-recovery-toast.md) — 不静默杀进程；force 接手；扫光加载 toast 常驻到标签打开；入口共用解析器；2026-12-28 修订：标签只认同源 DSH 应用页，排除同端口 `/api` 插件/接口页
- [0038 浏览器更多操作菜单按标签定位 DevTools、清理站点化、重载只影响当前标签](./0038-browser-menu-devtools-and-cleanup-scope.md) — DevTools 按 tab 定位；发布版逐 WebView 控制 inspector；清理带完成回执；清缓存后只重载该标签；2026-12-20 修订：提示卡省略桌面版限定，菜单末尾新增经确认的删除全部书签
- [0039 下载卡片以记录为骨架，重下载复用记录，迁移只搬记录内文件](./0039-download-card-file-state-and-migration.md) — 瞬时文件状态 + 单列表；同文档下载避免新建标签；pending 复用原 id；tracked-only 迁移
- [0040 Markdown 预览内嵌资源统一走工作区媒体端点](./0040-markdown-preview-embedded-media.md) — 复用 `/workspace/media`；远程 PDF 不内嵌
- [0053 默认浏览器接管仅限 http/https/.html，必须经系统确认并保留外部打开兜底](./0053-default-browser-takeover.md) — HKCU 候选注册 + UserChoiceLatest 回显；中心/面板内部与外部打开分离；移除外部/文件打开设置
- [0071 桌面壳迁 Rune（桌面 + Web 同期），立即移除 WebView2 与旧浏览器数据](./0071-rune-shell-and-immediate-webview2-removal.md) — 不迁移旧数据，Web 端浏览器保留 iframe 降级，CEF 仅桌面
- [0072 桌面浏览器使用 CEF 158.1.0 OSR sidecar，由 Adlo 自建引擎发布链并裁剪移植 OpenCode MIT 源码](./0072-cef-osr-engine-and-adlo-release-chain.md) — 底层取 anomalyco/cef-builds 钉版 158.1.0；Windows x64 先行
- [0074 全面迁移 Rune：1:1 对等基线、分片顺序与冻结 React 新功能](./0074-full-rune-migration-parity-and-milestones.md) — 移除 Tauri/React 壳保留 adl-server；壳基座先行；桌面优先、Web 跟随；去 Tauri 依赖

## 品牌、工具链与 Git 可视化

- [0013 品牌改名后保留 `adl` 工程前缀](./0013-retain-adl-prefix-after-rename.md)
- [0014 分支配色优先保持稳定，超过色板容量时允许复用](./0014-stable-branch-color-assignment.md)

## 发布与应用更新

- [0026 应用更新走官方 updater，清单双源（Gitee 优先、GitHub 兜底）](./0026-app-update-via-official-updater-dual-source.md) — 签名不可关闭；只发 NSIS 按当前用户安装；Gitee 清单落仓库 raw 文件；2026-12-26 修订：暂存包持久化与重验签、应用直接启动安装器
- [0027 更新安装不设拦截弹窗：下载完成用铃铛绿点与卡片文案告知](./0027-update-install-without-confirmation-dialog.md) — 卡片文案须写明立即关闭并重启；2026-12-26 修订：暂存包跨重启恢复、取消 24h 提示节流、未跳过版本自动补卡
- [0028 发布只走本地脚本，不引入 CI](./0028-local-release-scripts-only.md) — 密钥与令牌不出本机；脏工作区默认拒绝发布

## 质量门禁与远程 CI

- [0049 远程 CI 只兜底质量门禁](./0049-remote-ci-for-quality-gates.md) — push 跑 `check:repo`；nightly/tag/手动跑 `check:all`；失败自动开 issue；发布仍走本地脚本（0028）

## 终端

- [0050 终端 PTY 使用随包 OpenConsole（conpty.dll）透传原始 VT](./0050-terminal-pty-uses-bundled-openconsole.md) — 关掉 in-box conhost 重绘；`dwFlags=0` 即 passthrough；失败回退 in-box；x64 随包，其它架构回退
- [0051 终端拖拽缩放冻结网格，光标行由模拟器重排](./0051-terminal-resize-freeze-and-cursor-reflow.md) — **已废弃**（冻结策略由 0058 取代；xterm 路径已由 0057 删除）
- [0052 终端输出合批与有界背压](./0052-terminal-output-coalescing-and-backpressure.md) — 32 KiB/8 ms 合批；WS 出站有界（背压到 PTY）；前端 xterm 解析预算与渲染器决定已由 0057 取代；生产保留性能计数（自动采样策略见 0056）
- [0057 终端引擎迁移到 Rust 原生 libghostty-vt，前端自建渲染器](./0057-terminal-engine-libghostty-vt.md) — 引擎在 adl-server，官方预编译 DLL 1.1.0 + 校验/源码锁；前端 WebGL2+Canvas2D 自建渲染（含连字、Kitty 图形、搜索、无障碍）；一次性切换删除 xterm
- [0058 终端连续 resize 与滚动交互按 Ghostty 模型收敛](./0058-terminal-continuous-resize-and-smooth-scroll.md) — 去掉 120ms 冻结改为 rAF 连续合并；滚动条本地乐观浮点预览 + 行去重 + 松手确认；滚轮帧内聚合；WebGL2 图集 tile 级 texSubImage2D
- [0059 终端光标闪烁、输入回底、拖拽增益与菜单外点关闭对齐 Ghostty 默认](./0059-terminal-cursor-blink-scroll-and-menu-behavior.md) — 后端默认 mode 12 开启；聚焦 600ms 闪烁、失焦静态空心、预编辑实心（预编辑 caret 表现由 0061 修订）；输入/粘贴回底而纯输出不回；滚动条 1.5× 增益；菜单外点用 pointerdown 捕获
- [0061 终端快捷键隔离、输入协议与渲染几何补充决策](./0061-terminal-shortcut-isolation-input-and-rendering.md) — 终端查找默认 `mod+alt+f` 且系统/IME 保留组合拒绝录制、AltGraph 不匹配不录制；整数设备像素网格/NEAREST 图集/块元素与 `ARMS` 框线几何；IME 预编辑末尾 caret 与后续文本右移（2026-12-25 修订）、宽字符 2 格反色光标、闪烁重置与 OSC 22 指针形状；彩色 emoji 走独立彩色纹理批次（2026-12-28 修订）；dirty=0 光标帧/同步输出/win32 配对 release
- [0062 终端控制状态可见性重放与活动窗口高亮默认关闭](./0062-terminal-control-replay-and-active-highlight-default.md) — 视图重新可见时重放 `mouseTracking` 与已宣布的 OSC 22 `mouseShape`，普通 shell 不广播隐式 `Text`；活动窗口高亮在 store/持久化回退/网格 prop 三处默认关闭，保留手动开启与显式持久化恢复
- [0065 终端多窗格布局以切分树为拓扑真源，恢复自动布局保拓扑均分](./0065-terminal-pane-layout-tree-and-restore.md) — `mode + tree + freeRects`；均分几何/边界段由树派生、拖拽只改节点比例并同步全段；自由恢复自动布局回原均分拓扑并均分；旧 v0.1.11 网格迁移为含占位叶的树
- [0066 WSL 发行版手动检测与注入终端 Shell 类型菜单](./0066-wsl-detection-and-injection.md) — 只手动检测、检测快照与注入选择持久化；仅已注入且可用项进入三处菜单；失效项菜单同步移出、设置组保留置灰至手动移出
- [0067 终端 OSC 52 剪贴板桥：仅文本、仅聚焦会话](./0067-terminal-osc52-clipboard-bridge.md) — 仅前台聚焦终端可经 OSC 52/Kitty 协议读写宿主剪贴板纯文本；空载荷清空、空串写零长度文本、读无文本与失败区分；焦点 fail-closed 且窗口失焦/切换/卸载撤销
- [0068 WSL 会话中宿主托管 CLI 经受管启动脚本生效](./0068-wsl-hosted-cli-launch.md) — 托管生效才生成受管启动脚本与 rc（bash 经 `--init-file` 前置 PATH）；非强制 env 仅在空时导出并进 `WSLENV`；`wsl.exe` 只传 `/bin/sh <路径>`，未登记回退原参数、不改用户 WSL 文件；2026-12-28 修订：包装优先发行版原生 ELF `opencode`，无原生时才回退托管 Windows 可执行文件
- [0069 终端 resize 等待 PTY 确认并先排空旧几何输出](./0069-terminal-resize-waits-for-pty-ack.md) — 引擎延迟 `engine.resize` 到 `ResizeApplied` 后并置强制全量帧；reader 持锁排空合批器/已完成读取/无在途读时的管道字节（同步排空 50 ms、在途等待 5 ms，不探测同步管道，出口复检 `Ready`）再 resize 确认；超预算或未落地按 resize 后流

## 可观测性与诊断

- [0055 性能遥测默认自动采样并写有界滚动日志](./0055-auto-perf-telemetry-rolling-log.md) — 启动即每 10s 采样；2h 时间窗、单文件 16 MiB 分片、保留 12 个文件；只含度量；取代 0052 的默认不采样策略（其默认自动采样与常驻自动写入已由 0056 取代）
- [0056 性能遥测默认关闭，仅本地测试构建显式 opt-in](./0056-perf-telemetry-off-by-default-local-opt-in.md) — 正式发布编译期关闭自动遥测能力；dev 经 `ADL_PERF_TELEMETRY=1` / `--perf-telemetry` 显式开启（本地测试构建默认值已由 0060 修订）；保留手动入口与有界滚动写入；旧 `perf-logs` 不自动删除
- [0060 本地测试构建默认开启性能遥测，正式发布仍编译期关闭](./0060-local-test-build-autoperf-telemetry-default-on.md) — 本地测试构建 `VITE_ADL_PERF_TELEMETRY_DEFAULT=1` 默认自动采样；dev 仍显式 opt-in；正式发布 `ALLOWED=0`/`DEFAULT=0` 编译期关闭

## 插件系统（APS）

- [0044 自研 Adlo 插件系统，不做 Chrome/Edge 扩展兼容](./0044-self-hosted-plugin-system-not-webextension.md) — WebView2 原生扩展无 UI 入口、profile 级、无商店
- [0045 所有插件一律不可信（含用户自写），按身份显式授权](./0045-plugins-always-untrusted.md) — 声明+批准、可撤销、注入按 origin 限定
- [0046 插件内核与引擎适配层分离](./0046-plugin-kernel-engine-adapter-separation.md) — 内核独立 crate，环境差异用能力可用性声明
- [0047 插件双端一致性例外：导入仅桌面、注入不支持](./0047-plugin-dual-end-consistency-exceptions.md) — 声明式能力可用性，不伪造等价行为
- [0048 插件不设「域」：分类是唯一的组织维度](./0048-plugins-have-no-domain.md) — 删除每层渗透的域概念，组织权完全交给用户自建分类
- [0054 插件翻译模型管理仅限内置翻译插件身份，安装/卸载要求显式语言对](./0054-plugin-builtin-translate-models-restricted.md) — 保持现有能力 ID；宿主按 `adlo.builtin.translate` 身份强制；`translate.install/uninstall` 不再回落默认语言对
