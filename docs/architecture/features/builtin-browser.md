# 内置浏览器实现总结

> **体裁**：设计决策（架构与双模式契约）。实现快照（crate 细节）见 [analysis/adlo/features/builtin-browser.md](../../analysis/adlo/features/builtin-browser.md)。
>
> **网站图标模型**：共享站点元数据镜像是真源，导入书签的图标快照只播种不写持久层，被动列表用首字母占位——见 [ADR-0020](../../adr/0020-site-icon-mirror-and-bookmark-snapshot.md)。
> 「有标题但没有图标」不再视为已结算：被动条目由 `BrowserFavicon` 走 HTTP-only 补齐（同域 5s 限速、每分钟预算、排队不丢行），标签页/快捷站点失败时可回退静默渲染；显式「刷新网站图标与标题」固定 HTTP-first 取图标 + 静默渲染取标题。启动不再批量预热隐藏 WebView——策略见 [ADR-0033](../../adr/0033-on-demand-site-metadata-and-explicit-refresh.md)，墓碑与别名回写见 [ADR-0021](../../adr/0021-site-meta-failure-tombstone-and-alias-backfill.md#决策) 与 [KB](../knowledge-base/browser/favicon-meta/browser-favicon-title-only-selfheal-2026-11-19.md)。

## 摘要
为右侧面板浏览器工具实现了完整的双模式内置浏览器功能。Tauri 桌面模式使用原生 child WebView（multiwebview），浏览器预览模式使用 `<iframe>` 直连 + 外部浏览器降级按钮。

## 架构变化

### 新增模块

| 模块 | 类型 | 说明 |
|------|------|------|
| `crates/browser` | Rust crate | `BrowserManager` 封装 Tauri child WebView 生命周期 |
| `src-tauri/src/commands/browser.rs` | Rust commands | 8 个 IPC 命令（create/destroy/navigate/go_back/go_forward/reload/set_bounds/eval） |
| `BrowserBridge` | TypeScript 接口 | 在 `DigitalLifeBridge` 中新增 `browser` 子接口 |

### 修改文件（共 14 个）

| 文件 | 变更 |
|------|------|
| `crates/browser/Cargo.toml` | 新增 crate 定义 |
| `crates/browser/src/lib.rs` | BrowserManager 实现（8 个方法 + on_navigation 事件） |
| `Cargo.toml`（根） | workspace.members 增加 `crates/browser` |
| `src-tauri/Cargo.toml` | 引用 adl-browser，tauri 启用 unstable feature |
| `src-tauri/tauri.conf.json` | 显式 CSP（含 frame-src 指令增量） |
| `src-tauri/capabilities/default.json` + `browser-remote.json` | 注册 browser IPC 命令权限（仅有的两个 capability 文件，禁 `"all"`/`"**"`） |
| `src-tauri/permissions/digital-life.toml` | browser 命令白名单 |
| `src-tauri/src/state.rs` | AppState 增加 browser_manager 字段 |
| `src-tauri/src/setup.rs` | 初始化 BrowserManager |
| `src-tauri/src/commands/mod.rs` | 注册 browser 模块 |
| `src-tauri/src/main.rs` | invoke_handler 注册 8 个 browser 命令 |
| `frontend/src/shared/ipc/browser.ts` | 新增 BrowserBridge 接口（`DigitalLifeBridge` 的 `browser` 域） |
| `frontend/src/tauri-bridge/` | 实现 browser.* 桥接方法 |
| `frontend/src/preview-bridge/` | browser.* 真实等效实现（iframe + 前端历史栈，禁空实现） |
| `frontend/src/mock-bridge.ts` + `mock/` | browser.* 内存模拟 |
| `frontend/src/app/regions/right-panel/panels/BrowserPanel.tsx` | 核心重构：双模式 navigator + iframe + 历史栈 |
| `frontend/src/app/regions/right-panel/types.ts` | 清理 browserWebViewAvailable |
| `frontend/src/app/regions/right-panel/hooks/useBrowserPanelProps.ts` | 同步 prop 变更 |
| `frontend/src/app/regions/right-panel/hooks/useRightPanelViewProps.ts` | 同步 prop 变更 |
| `frontend/src/app/i18n/{zh-CN,en-US}/browser.ts` | 浏览器文案（i18n 领域拆分） |
| `frontend/src/styles/regions/` + `rightpanel.css` | 浏览器面板样式（已分散，无单体 browser-panel.css） |

## 双模式架构

| 功能 | **Tauri 桌面模式** | **浏览器预览模式** |
|------|--------------------|--------------------|
| 页面渲染 | 系统 WebView（`window.add_child`） | `<iframe>` 嵌入 |
| URL 导航 | `browser_navigate` IPC → `window.location.href =` | 设置 `iframe.src` |
| 后退/前进 | `browser_go_back`/`browser_go_forward` IPC | 前端历史栈（最多 50 条） |
| 刷新 | `browser_reload` IPC | `iframe.contentWindow.location.reload()` |
| URL 变化监听 | `on_navigation` → `digital-life://browser-url-changed` 事件 | 前端直接设置 src |
| 降级按钮 | 无（WebView 已足够） | "在外部浏览器打开"浮动按钮 |
| WebView 生命周期 | `safeInvoke` 动态 import `@tauri-apps/api/core` | 无（不需创建 WebView） |

## 状态管理

浏览器状态位于 8 个 browser 切片（`browser/tabs/bookmark/history/folders/landing/searchEngines/downloads`），经 `stores/persisted/registry.ts` 中心登记表持久化（`adl:ui.*` 键，唯一写盘入口；禁止 slice 自建 localStorage 写入）：`browserTabs`、`browserActiveTabId`、`browserBookmarks`、`browserHistory`、`browserNavigatorWidth`、`browserNavigateInPlace` 等。

## 快捷键

| 快捷键 | 作用 |
|--------|------|
| `Ctrl+L` | 聚焦地址栏 |
| `Alt+Left` | 后退 |
| `Alt+Right` | 前进 |
| `F5` | 刷新 |

## 2026-11 增量（智能体站点链接与本地文件）

| 能力 | 契约 |
|------|------|
| 智能体站点链接拦截 | 仅白名单 origin + 拦截开启时生效；`<a>` / `window.open` / 可配置规则（`button, a, [role]` 的 `title`/`data-*` 等）三条入口统一走 agent-link 事件；`<a>` 命中后 `preventDefault + stopImmediatePropagation`，避免页面自身 `window.open` 再发一条（重复标签）。 |
| 规则配置 | 设置组 `openMethod:agentSiteRules`：全局规则增删改/恢复默认；白名单站点条目下覆盖（增删改/停用全局规则/恢复站点默认）。站点规则先于全局规则合并，同 id 时站点规则替换全局；`disabledRuleIds` 只作用于全局规则。规则随 `setAgentIntercept` 与新 WebView 创建流注入 `window.__adlAgentRules`（JS 不保留副本）。`fileLike` 预设固定 `action=file`，`regex` 可选 `file`/`url`；`url` 相对值按页面解析且只收 http(s)，`file` 只收 `file://`/盘符/UNC。 |
| 打开落点 | 链接打开后主动切换可见宿主：文件（面板方式）→ 右侧「文件」面板；网址（面板方式）→ 右侧「浏览器」面板；网址（中心方式）→ 中心新标签并激活；外部打开不经应用面板。 |
| 未知工作区文件 | agent-link 的绝对路径若不属于任何已知工作区，**不登记侧栏工作区**：为文件所在目录创建内存隐藏工作区（`removedFromSidebar`，不落盘、不进侧栏），读取/保存按该目录解析；磁盘变更不监听，选中且有文档基线时保存前读盘比对并走冲突卡片。 |
| 本地文件地址栏 | 支持 `file:///`、Windows 盘符与 UNC；路径段百分号编码（`#`/`?`/`%` 不再被当 URL 语法）；可渲染扩展（HTML/图片/文本/Markdown/JSON/XML/CSV/PDF/音视频）内嵌打开；浏览器预览模式只 toast。 |
| WebView2 环境 | 同一 UDF 的所有 WebView 必须使用逐字一致的参数串（含 wry 默认 `--disable-features` + `--allow-file-access-from-files`），否则 `0x8007139F`。主窗口、面板、中心、静默、分隔条同源；单源与进程环境变量优先级见下方 2026-12 增量。 |
| 本地页元数据 | App 根 `useGlobalBrowserMeta` 单点订阅原生 meta 与广播；`file:` 允许更新标签标题且不写 HTTP 元数据缓存；`browser-page-ready` 对 `file:` 放行，本地页加载完成即揭示。 |
| 系统媒体卡片镜像 | Adlo 关闭 Chromium `MediaSessionService`（其会话归属 `msedgewebview2.exe`，卡片恒「未知应用」），系统卡片由宿主 Rust SMTC 承载。注入脚本 `init_script.js` 把站点 `navigator.mediaSession` 标题与页面媒体元素状态以 `{type:'adl-media'}` postMessage 上报（播放事件即时报，`timeupdate` 约 900ms 节流）；Rust 解析后发 `digital-life://browser-media-state`（`{tabId,title,paused,ended,position,duration}`）。前端 `useBrowserSystemMedia` 把每个标签登记为 `tab:<id>` 媒体源，由 `systemMediaSession` 统一仲裁（本地预览与标签页**同级、无优先级**，多播放源每 3s 轮播，暂停源回退，播放快照 5s / 暂停 5min 过期）；卡片按钮经 `browser_media_control_tab` 注入 `play/pause/stop`。浏览器预览模式该域 `supported:false`（no-op），页面音频仍由 `navigator.mediaSession` 自行接管。 |
| 页面内新窗口请求 | 普通 `target=_blank` / `window.open` 链接经 `init_script.js` 的 `{type:'open-new-tab'}` postMessage 或 Tauri `on_new_window` 上报；事件载荷带发起标签 `tabId`，前端 `browserOpenNewWindowTab` 按来源宿主落地（中心 → 中心新标签，面板 → 面板新标签），fresh 标记由 store 供两宿主共享。明确下载信号按 [ADR 0039](../../adr/0039-download-card-file-state-and-migration.md) 执行[同文档下载](../../GLOSSARY.md#浏览器)，不进入新标签路由。`tauri-plugin-shell` 注入的 body 自动外开监听器在子 WebView 被跳过（子 WebView 无 shell capability，否则 `preventDefault` 会吞掉链接）；智能体站点拦截只作用于正文，站点自身 chrome 不拦截。链路见 [browser-link-interception.md](../../knowledge-base/browser/browser-link-interception.md) / [ADR 0043](../../adr/0043-browser-subwebview-blank-links-own-the-tab.md)。 |



## 2026-12 增量（默认浏览器接管与工具栏/菜单规范）

| 能力 | 契约 |
|------|------|
| 默认浏览器接管 | Windows 仅注册候选能力并接管 `http`/`https`/`.html`（HKCU，不能静默修改；注册表/状态读写经 `spawn_blocking` 离 UI 线程）；设置页只读回显（`UserChoiceLatest` 优先，旧 `UserChoice` 回退），状态轮询仅在设置面板可见时运行（隐藏暂停，focus/visible 回显），经「打开系统设置」引导用户确认；`html_default` 同时作为 `.html` file URL 的外部打开兜底判定。 |
| 外部打开兜底与单实例 | 默认关联指向 Adlo 时，应用内「在外部浏览器打开」开其它已安装浏览器；二次启动经命名 mutex + 命名管道转发目标到主实例并由 `external_open_take_pending` 消费；Windows 非测试构建使用 GUI 子系统避免控制台闪窗。 |
| 打开方式收敛 | `LinkOpenMethod` 仅 `middle`（默认中心）/ `panel`；`FileOpenMethod` 与 `external` 移除，本地文件链接固定右侧文件面板；「外部链接打开位置」独立控制系统交给 Adlo 的链接（仅三项全部默认时显示）。 |
| 菜单卡片滚动条规范 | 菜单卡片默认仅纵向滚动：`MenuScrollArea` / `RevealScrollbar` 细线 overlay 垂直滚动条（静止 3px → 悬停/激活 5px，不占布局），隐藏系统原生条；滚动区 `overflow-y: auto; overflow-x: hidden`，横向溢出以省略/换行/卡片宽度收口且不挂水平条；设置下拉列表同样仅纵向滚动。先判断某轴是否必要再使用对应轴滚动条；嵌套子菜单展开时一级滚动区 `overflow: visible` 放行。 |
| 浏览器工具栏窄态 | 中心工具栏（最小显示宽度 360px）在 `@container adlo-browser-toolbar-mid (max-width: 200px)` 下保留地址框紧凑图标态：仅隐藏文本预览并收紧内边距/间距，复制/收藏按钮在该宽度下完整显示；右侧面板工具栏中段内层 `min-width: 260px`，面板变窄时由中段 `overflow: hidden` 右缘连续抽屉式裁剪，不逐项隐藏控件。 |
| 新建标签页窄态 | 中心与右侧面板着陆页共用 360px 最小布局宽度（右侧 `.adl-rightpanel .adl-browser-landing { min-width: var(--center-width-min, 360px); }`）；右侧主区窄于 360px 时保持同款布局并由应用右边缘（`.adl-tool-primary--browser` `overflow: hidden`）裁剪，不再有按宽度重排的 `@container browser-landing` 查询。 |

## 2026-12 增量（加深轮：WebView2 启动参数单源）

| 能力 | 契约 |
|------|------|
| WebView2 启动参数 | 参数串常量在 `src-tauri/src/webview2_args.rs::WEBVIEW_ADDITIONAL_ARGS`（含 `--allow-file-access-from-files`）。`main.rs` 在 `single_instance::boot` 启动管道线程前写入 `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS`，并在启动日志打印 `webview2 startup args` 行的实际参数串；WebView2 对该环境变量的优先级高于 wry 传入的 environment options，可选 `ADL_WEBVIEW_DEBUG_PORT` 只追加一次 `--remote-debugging-port`（仅 ASCII 数字端口）。子 WebView builder 复用同一常量；`tauri.conf.json` 的 `additionalBrowserArgs` 是独立字面量，由 `browser_webview_setup.rs` 的 `main_window_shares_webview_additional_args` 测试锁定与常量逐字一致。 |

## 2026-12 增量（加深轮：浏览器事件状态与插件自动注入）

| 能力 | 契约 |
|------|------|
| 浏览器事件去重与 favicon 缓存 | `crates/browser/src/browser_event_state.rs` 的 `EventLedger` 在一把锁内按 `tabId` 保存 url（4s）/meta（2s，url+title+favicon）/history（500ms）去重状态与 per-tab favicon 缓存（全局 256 条 FIFO）；`on_navigation` 带 `tabId`，postMessage/DocumentTitleChanged/FaviconChanged/HistoryChanged 统一委托（标题+缓存同锁解析）；`destroy_tab` / `destroy_silent_webview` 调用 `forget_tab` 一次清理；`webview2_message::shared` 仅保留计数器；锁中毒 `into_inner` 恢复；前端事件形状不变（`browser-url-changed` / `browser-meta-changed` 均带 `tabId`）。 |
| 插件自动注入激活闸 | 页面加载自动注入先读 `active_plugins_for_tab(tabId)`：空集合零 HTTP / 零读盘 / 零占位；非空仅以 `{url, ids}` 请求 `/plugin/content-scripts`，服务端仅评估请求 ids（多 id 单条失败按 id 隔离：缺失/陈旧 id → `PLUGIN_UNAVAILABLE`，其它 → `SCRIPT_UNREADABLE`，不影响其余 id；单元素保留错误映射）；响应后仍按实时 `is_activated` 过滤，抓取期间页面已导航则丢弃旧页结果。 |

## 已知限制

| 限制 | 影响范围 |
|------|----------|
| iframe 受 `X-Frame-Options` 限制 | 浏览器预览模式约 80% 网站无法内嵌显示 |
| Cookie/登录态不支持 | 全局限制，需要登录的网站无法正常交互（清理能力已实现，见下） |
| 无法按 origin 清 HTTP 缓存 | Chromium/WebView2 不提供该能力（CDP storage type 枚举里没有 HTTP cache）；「清除本站缓存」只清站点数据缓存（Cache Storage / Service Worker / IndexedDB / LocalStorage 等），HTTP 缓存只能全局清 |
| DevTools 不能做开关 | WebView2 的 `is_devtools_open` 恒 false、`close_devtools` 为空实现；菜单项为「打开开发者工具」（独立窗口） |

## 2026-11 增量（更多操作菜单与开发者工具）

| 能力 | 契约 |
|------|------|
| 开发者工具 | 新增 `browser_open_devtools(tabId)`，按 tab 从共享 WebView 池解析 `adl-browser-view-{tabId}` 并打开**该标签页**的 DevTools（独立窗口）。中心与右侧面板共用 hook，按 tabId 定位，天然一致；不复用 Tauri `internal_toggle_devtools`（无 label 时命中应用壳，且 release 未注册） |
| 发布版 inspector 边界 | `devtools` feature 进 `default`；补丁运行时对未显式设置的 WebView 回落 `unwrap_or(true)`，因此应用壳窗口、静默 WebView、分隔条 WebView 都显式 `.devtools(false)`，仅可见标签页开 inspector。应用壳在 debug/release 都不开放 inspector |
| 强制刷新 | CDP `Page.reload{ignoreCache}`；派发失败尝试普通刷新并记 warn，不对外宣称「已忽略缓存」 |
| Cookie 清理 | 「清除本站 Cookie」= `CookieManager.GetCookies("")` 全量快照 + host（含父域）域名过滤 + 逐条 `DeleteCookie`；「清除全部 Cookie」= `Network.clearBrowserCookies`。父域 cookie 被删会连带影响同父域兄弟子域 |
| 缓存清理 | 「清除本站缓存」= `Storage.clearDataForOrigin`（`cache_storage,service_workers,indexeddb,local_storage,file_systems,websql,shader_cache`，**排除 cookies**）；「清除全部缓存」= `Network.clearBrowserCache` |
| 清理后重载 | 四项清理（本站/全部 × Cookie/缓存）都在各自的完成回调里对当前标签发一次 `Page.reload{ignoreCache}`，只重载该标签，不触碰另一宿主前台标签与所有后台标签；重载未发出时回执错误，不报成功 |
| 完成回执 | 平台层在 CDP/CookieManager 回调中经 `CleanupDone` 回传真实结果；命令层 `await_cleanup`（`spawn_blocking` + 20s 超时）等回执后才返回，失败/超时经 `IpcResult` 让前端提示错误，不再「发出即成功」 |
| 菜单收敛 | 删除「复制网址」（地址栏已有复制按钮）与「清除历史」（历史面板自带删除入口）；Cookie 两项相邻、缓存两项相邻，组间一条分隔线；桌面专属项在预览模式禁用，提示卡不重复桌面版限定文案 |
| 菜单书签清理（2026-12-20） | 菜单末尾独立分隔线后提供「删除全部书签」（带 `!` 提示卡），点击先弹确认框，确认后清空工作区与自建目录书签并保留目录结构；导航器工具栏不再单独放垃圾桶按钮；「已打开标签页」模式关闭全部标签按钮 tooltip 使用短文案「关闭全部标签页 / Close all tabs」 |
| 相关决策 | [ADR 0038](../../adr/0038-browser-menu-devtools-and-cleanup-scope.md) |

## 经验教训（已迁移至 knowledge-base）

> 本节历史修复明细已全部迁移，知识库为唯一真源。此处仅保留导航索引。

- [knowledge-base/browser/builtin-browser.md](../../knowledge-base/browser/builtin-browser.md) — 浏览器经验汇总
- [browser-bookmark-tuple-dedup-and-title-isolation-2026-08-15.md](../../knowledge-base/browser/bookmark/browser-bookmark-tuple-dedup-and-title-isolation-2026-08-15.md) — 书签 (url, title) 元组语义 + 标题隔离
- [browser-history-navigation-2026-08-14.md](../../knowledge-base/browser/history/browser-history-navigation-2026-08-14.md) — 历史导航归一化 + 智能回退 + 标题来源门控
- [browser-site-meta-cache-2026-08-13.md](../../knowledge-base/browser/favicon-meta/browser-site-meta-cache-2026-08-13.md) — 网站元数据三层持久化缓存
- [browser-silent-warmup-tombstone-2026-11-12.md](../../knowledge-base/browser/favicon-meta/browser-silent-warmup-tombstone-2026-11-12.md) — 历史：启动批量预热重复静默抓取，失败零缓存 + 重定向键分叉
- [browser-favicon-title-only-selfheal-2026-11-19.md](../../knowledge-base/browser/favicon-meta/browser-favicon-title-only-selfheal-2026-11-19.md) — 标题-only 条目永不补图标 + 组件级自愈 + 惯例兜底
- [browser-bookmark-favicon-snapshot-2026-11-12.md](../../knowledge-base/browser/favicon-meta/browser-bookmark-favicon-snapshot-2026-11-12.md) — 书签网站图标重复转圈 + 导入图标快照播种（配 ADR-0020）
- [browser-folder-delete-bookmark-cleanup-2026-06-30.md](../../knowledge-base/browser/bookmark/browser-folder-delete-bookmark-cleanup-2026-06-30.md) — 书签删除跨域污染修复
- [browser-spa-navigation-title-sync-fix-2026-06-28.md](../../knowledge-base/browser/navigation/browser-spa-navigation-title-sync-fix-2026-06-28.md) — SPA 导航标题同步
- [browser-history-recording-fix-2026-06-26.md](../../knowledge-base/browser/history/browser-history-recording-fix-2026-06-26.md) — 历史记录不记录 6 Bug
- [browser-tab-meta-deferred-creation-2026-06-25.md](../../knowledge-base/browser/favicon-meta/browser-tab-meta-deferred-creation-2026-06-25.md) — 标签延迟创建 + 同步渲染
- [browser-meta-sync-mechanism-2026-06-25.md](../../knowledge-base/browser/favicon-meta/browser-meta-sync-mechanism-2026-06-25.md) — WebView2 原生标题/favicon 事件 + 多源去重
- [browser-navigation-mode-toggle-2026-06-20.md](../../knowledge-base/browser/navigation/browser-navigation-mode-toggle-2026-06-20.md) — 导航模式切换 + 自动刷新修复
- [browser-url-sync-fix-2026-06-04.md](../../knowledge-base/browser/navigation/browser-url-sync-fix-2026-06-04.md) — 地址栏 URL 同步
- [webview2-udf-environment-conflict-2026-11-12.md](../../knowledge-base/browser/navigation/webview2-udf-environment-conflict-2026-11-12.md) — WebView2 同一 UDF 环境参数必须逐字一致（0x8007139F）

## 2026-11-24 增量（共享 profile、中心标签与下载/生命周期）

| 能力 | 契约 |
|------|------|
| 共享浏览配置文件 | 设置「浏览器 → 共享浏览配置文件」默认开：中心与右侧面板共用默认 UDF；关闭后中心回到独立 UDF（ADR 0001 修订版）。标签在创建时快照该选择，挂起重建/重启恢复沿用；设置切换只影响此后新建标签。静默取元数据始终独立 UDF。 |
| 中心/面板标签 | 中心与面板共用一个 WebView 池；中心非活动且不在池中的浏览器标签显示 `is-suspended`（与面板 evicted 同口径）。入口页打开 DSH 时新建标签就地转换、不新增中心标签；复用已在中心的 dsh 标签只聚焦并移除入口页。 |
| DSH 打开与恢复 | `/dsh/open` 默认不杀任何进程：3080 被占用（含用户外部启动的 dsh）返回 `status=port_occupied` + 占用者列表，前端确认框（说明 → 进程列表 → 警告 + 问句）确认后以 `force=true` 结束占用者并拉起项目内版本；端口空闲但托管进程已死时自动恢复，超过 1.2s 显示扫光加载 toast「正在启动 DeepSeek Harness…」/「正在自动恢复…」，常驻到 DSH 标签打开。全部入口共用 `ensureDshUrl`（[ADR 0035](../../adr/0035-dsh-port-conflict-confirm-and-recovery-toast.md)）。 |
| 新标签与 referrer | `target=_blank`/`<area>`/修饰键点击经 postMessage 带 referrer（默认策略同源完整 URL、跨源 origin；遵守 `rel`/`referrerpolicy`/meta/降级）；前端一次性消费并在关闭标签时清理。原生 `NewWindowRequested` 与浏览器模式不携带。 |
| 地址栏 | 带 scheme 的输入只做完整 URL 精确匹配（忽略末尾 `/`），不做历史前缀匹配；无 scheme 的 host/IP 仍保留历史补全。 |
| blob 下载 | 显式 `<a download>` 的 `blob:` 链接全站接管，经 postMessage 交给宿主落盘；64 MiB 原始字节上限、文件名净化/截断（basename、255 字符、保留扩展名）、失败 toast、`source_tab_id` 挂起保护。 |
| 画布背景 | 注入背景只作用于 `about:` 文档；真实页面保持浏览器默认白色画布。WebView2 预首帧由 `SetDefaultBackgroundColor` + Profile 色板承担，画布取中性色（暗 `#e0e0e0` / 亮 `#f2f2f2`），不跟随应用主题。 |
| sidecar 生命周期 | `adl-server` 由 Windows Job Object（`KILL_ON_JOB_CLOSE`）接管，父进程被强杀时由系统终止；正常退出由 `RunEvent::Exit`/`ExitRequested` 调 `terminate()`。 |
| file:// 崩溃防线 | 浏览器/静默 WebView 不注册 wry IPC handler；注入脚本只在 http(s) 文档发宿主消息；标题回填同样加协议守卫。重新 vendor 由 `src-tauri` 源码断言兜底。 |

> 详细根因与失败迭代见 [browser-embedding-hardening-2026-11-24.md](../../knowledge-base/browser/browser-embedding-hardening-2026-11-24.md)。

## 2026-11-25 增量（落地页复制与标签悬停操作）

| 能力 | 契约 |
|------|------|
| 落地页右键复制 | 快捷站点右键菜单「复制链接」复制保存的 URL；端口右键菜单「复制链接」复制 `http://{host}:{port}`，「复制PID」按端口实时调用 `browser_get_port_details` 取占用进程 pid（多个以换行分隔），无进程时 toast「未找到占用该端口的进程」。 |
| 已打开标签页悬停操作 | 右侧面板「已打开标签页」行悬停/聚焦（`:focus-within`）显示「在中心显示」+「关闭」两个图标按钮；前者复用 `IconArrowUpLeft`（与右键菜单同图标）并调用 `centerShowBrowserTab`（移动，不新建）。 |

## 2026-11-26 增量（背景素材、拖放与视频舞台）

| 能力 | 契约 |
|------|------|
| 背景素材托管 | 自定义背景的图片/视频不被读成 data URL。桌面端由 Rust 复制到应用数据目录 `adl-backgrounds/`，前端只保存绝对路径并用 Tauri asset 协议流式加载（`assetProtocol.scope` 仅放行该目录，CSP img/media 允许 `http://asset.localhost`）；浏览器端存 IndexedDB Blob + object URL。无文件大小上限。 |
| 背景选择与清理 | `browser_pick_background_file` 只返回源路径（选完才进入 importing），复制统一走 `browser_import_background_file`；清理延迟 4s，并保留「执行时当前配置」引用的素材，避免切换背景时旧 URL 读不到文件。新的导入/应用会取消上一次待执行的清理；Rust 侧 import 与 prune 共用串行锁，单个素材删除失败只告警并继续。 |
| 原生文件拖入 | 桌面端以自有 OLE `IDropTarget` 为唯一原生通道：`drop_target.rs` 在 WebView2 子窗口注册 target（独立 STA 线程 + 消息泵），落点写入短期队列（3s 过期）并广播 `adl:file-drop`；前端 `useDragDropWorkspace` 订阅该事件，`browser_take_pending_drop` 轮询作为事件丢失时的兜底。覆盖层（自定义背景弹窗）先消费，未消费才「打开工作区」。`main.rs` 的 `RunEvent::WindowEvent::DragDrop` 仅在 OLE 注册失败时作为兜底（Windows 上 wry 的 target 已被替换，不会触发）。浏览器模式走 HTML5 drop。 |
| 视频舞台 | 整个应用只有一个隐藏主 `<video>` 负责解码/进度/音频；每个可见着陆页显示面（面板 / 中心 / 弹窗预览）只渲染 `<canvas>` 镜像（单 rAF，约 30fps）。素材以 `assetPath / assetId` 指纹识别，同一素材的多个显示面不重复换源，所以弹窗预览与背景进度、音频一致。 |
| 后台播放与音频仲裁 | 着陆页隐藏（面板收起、切工具、中心切标签、窗口不可见）时主视频继续播放并静音；任一可见显示面恢复配置音量；显示面注销时重新判定音频，避免后台残留声音。带声自动播放被拒时回退静音播放。 |
| 填充与自由调整 | 图片支持铺满/适应/平铺（平铺按 33% 宽度重复整图）；视频只有铺满/适应。三种模式共用拖拽平移 + 滚轮缩放 + 右上角复位；媒体在外层裁剪容器内变换，不越界；切换填充模式复位调整。 |

> 详细根因见 [windows-file-drop-2026-11-26.md](../../knowledge-base/tauri-backend/windows-file-drop-2026-11-26.md)。

## 2026-11-27 增量（下载卡片文件状态与路径迁移）

| 能力 | 契约 |
|------|------|
| 下载卡片 | 以 `download_history` 为骨架的单列表，按 `created_at DESC` 排序，不再按状态分组；不扫描目录、不混入非 Adlo 文件。工具栏下载按钮的进度环 / 角标仍由 `activeDownloads` 驱动。 |
| 文件状态 | `download_file_states` 批量 `stat`，只在打开卡片、路径变更完成、窗口重新聚焦（节流）时刷新；`completed` 存在且非默认目录显示「非默认位置」+ 完整路径 tooltip，缺失则变暗 + 删除线 + 不可打开，状态错误原因显示在 tooltip。事件（started / finished / paused / resumed / canceled / error）与移除 / 删除 / 清空历史时失效缓存。 |
| 同文档下载 | 普通 `target=_blank` 下载链接（带 `download` 属性或明确下载扩展名）在注入脚本里 `preventDefault()` 后经隐藏 iframe 触发当前 WebView 的 `DownloadStarting`，不新建可见标签 / WebView；`useBrowserUrlChange` 抑制地址栏被下载 URL 覆盖。普通站点的 `window.open` 仅对明确文件扩展名复用该隐藏 iframe，宽松路径候选保留原生新标签语义；重新下载仍用受控的 `window.location.assign`。 |
| 重新下载 | 仅 `completed` 缺失 / `failed` / `canceled` 且 http(s) 可用；单槽 pending（tab / URL / 15s 过期）命中后 `reset_for_redownload` 复用原 id，并更新实际 URL、路径与计时；兜底只允许同 tab（重定向 / 签名 URL）或注册时无 tab。Auto 走当前默认目录 + 冲突改名，Ask 照常弹保存框；失败 `failed`、取消 `canceled`，15s 无 started 则回滚准备态并 toast。 |
| 路径迁移 | `download_change_default_path` 先拦截 `in_progress` / `paused`，只搬记录内 `completed` 且存在的旧目录下文件，保留相对子路径、冲突改名并同步记录；旧目录其它文件保留，只在完全空且非保护目录时尽力删除。缺失跳过、部分失败带计数报 Err 且设置不切换，前端随后刷新列表。 |
| 启动期回收 | 无活跃操作的 `in_progress` 行标 `failed / Interrupted`，`paused` 不动；避免崩溃残留行永久阻止迁移。 |

> 决策见 [ADR 0039](../../adr/0039-download-card-file-state-and-migration.md)；根因与验收清单见 [progress-2026-11-27-080441.md](../../root-cause-to-close/2026-11/progress-2026-11-27-080441.md)。

## 2026-12-27 增量（DSH 恢复标签启动刷新）

| 能力 | 契约 |
|------|------|
| DSH 启动恢复 | 重启恢复的 DSH 标签在创建 WebView 前等待启动期恢复：存在 DSH 标签时调用 `/dsh/open(false)`，把裸根或旧 token 标签更新并导航到本次认证入口并回写 `dshLastUrl`；已进入站内子路径的标签保留原路由；无 DSH 标签、端口占用、错误响应或空 URL 时静默跳过，不弹确认框、不显示错误提示。App 启动自检与 WebView 生命周期复用同一启动恢复 promise，异常降级为未恢复；恢复更新 store URL 后由新 effect 用认证入口创建 WebView，URL 未变时按原 URL 继续原流程（[ADR 0035](../../adr/0035-dsh-port-conflict-confirm-and-recovery-toast.md)）。 |

> 根因与实测取证见 [dsh-restored-tab-startup-recovery-2026-12-27.md](../../knowledge-base/browser/dsh-restored-tab-startup-recovery-2026-12-27.md)。
