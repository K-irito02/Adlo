# 内置浏览器

桌面浏览器为 **Rune 壳 + CEF 158.1.0 OSR sidecar**（`adlo/rune-app` + `adlo/browser-engine`）；桌面 WebView2 浏览器实现与旧 profile 已移除，Tauri 过渡壳已移除。Web 端浏览器保留 iframe 和受限降级。运行边界见 [CONTEXT](../../../CONTEXT.md#浏览器-browser)；决策见 ADR 0071/0072/0073/0074。

## Rune + CEF（当前）

- **Rune 壳**（`adlo/rune-app`）：同一份 Rust 源码面向桌面与 wasm32；承载首启准备（`node → git → bash → cef → dsh → opencode`）、环境设置（CEF 只读行）、文件与变更、`/pty` 终端、浏览器面板（`browser.rs` 经本地 socket 消费 `cpu_frame`、`tab_update`、下载/扩展/CDP 事件，提供地址栏、前进/后退/刷新、书签/历史/站点规则/CDP 账本、截图与 favicon 展示）。
- **CEF 引擎**（`adlo/browser-engine`，feature `cef`）：`--listen <socket> --profile <dir> [--extension <crx>]` 在本地 socket 上承接换行 JSON 线协议并驱动 CEF 外部消息泵；支持标签创建/导航/前进后退/刷新/停止/聚焦/尺寸、鼠标键盘 IME 转发、OSR 帧（Windows D3D11 NT 共享纹理经 D3D11 staging 回读为 BGRA `cpu_frame`；Readback 失败不转发原始句柄、不发送 `shared_frame`；`ADLO_CEF_SOFTWARE=1` 走 Skia 软件路径）、下载（`<profile>/opencode-page-downloads`，5 MiB 上限）、页面标题/地址/历史状态、CRX3 生产验签/解包/`--load-extension`/持久化/热重载、书签/历史/站点权限持久化（`<profile>/browser/*.json`）、CDP 账本与真实 CEF DevTools 消息执行。
- **线协议兼容**：`EngineMsg::SharedFrame` 变体仍保留在 `browser-engine/src/wire/` 与 Rune 消费端以兼容协议形状；当前引擎没有生产者（GPU 帧统一回读为 `cpu_frame`），`Ready.software_frames` 回显 `Hello.software_frames`。
- **发布与依赖**：CEF 版本钉 `158.1.0`（CEF `158.0.7`、引擎 revision 77），取 `anomalyco/cef-builds` 钉版归档，Adlo 自建索引/校验/打包链；CEF 作为环境基础依赖由 `adl-env::providers::cef` 宿主托管，设置只读并保留刷新/诊断/runbook（`env-cef`）。引擎发布/校验约束见 [browser-engine/README.md](../../../adlo/browser-engine/README.md)。
- **边界**：Web 端浏览器保留 iframe/受限降级；页面元数据/下载管理数据服务仍在 `adl-browser`；`adl-server` 持有浏览器 HTTP 会话和站点数据入口。

## 历史记录：WebView2 宿主边界（迁移前）

> 以下段落记录迁移前的 WebView2/Tauri 行为语义，仅供追溯，不代表当前实现；新增实现以「Rune + CEF（当前）」为准。

桌面用同一 WebView2 池承载中心与面板；浏览器模式用 iframe 和受限降级。分清宿主路由、生命周期、会话和站点拦截，再决定改哪一层；运行边界见 [CONTEXT](../../../CONTEXT.md#浏览器-browser)。

### 宿主、标签和导航

- `adl-browser` 管理池、原生句柄与导航；`adl-server` 持有浏览器 HTTP 会话和站点数据入口。`BrowserBridge` 的 Tauri、HTTP、Preview、Mock 按 [IPC 清单](../../development/adding-an-ipc-domain.md)保持同形状。
- 底层浏览器标签用 `location` 标记独占宿主；面板/中心使用同一池。中心非活动且不在池中的标签可挂起，关闭/清空仅作用于当前宿主。缩放、可见性、销毁由拥有归属的 controller/observer 收口。标签与书签不是同类型，书签有独立目录与图标快照，身份规则见 [ADR 0017](../../adr/0017-bookmark-transfer-and-identity.md)。
- 普通新窗口请求按**发起标签所在宿主**落地，经宿主确认后建标签；同源历史和重定向的 URL 回写，与显式导航配合避免旧页覆盖当前页。下载链接通过受控隐藏 iframe 触发 DownloadStarting，不创建空白标签；`window.open` 的未知路径不凭扩展字形猜下载。见 [ADR 0043](../../adr/0043-browser-subwebview-blank-links-own-the-tab.md)。
- 正文智能体站点拦截需白名单 origin 与开启规则，`<a>`、`window.open` 和可配置规则入口汇入 agent-link，命中后阻止重复传播。文件走右侧文件面板，网址按选择去面板或中心；未知目录建内存隐藏工作区，不加入侧栏 watcher，写盘前重新校验。无特权本地 file 打开只在桌面可用；不支持 iframe 的站点在浏览器模式可外部打开。
- 打开入口统一由 store 的浏览器路由处理；地址栏带 scheme 的完整 URL 精确匹配不混入历史前缀补全，主机/IP 仍允许补全。落地页复制与“已打开标签页”悬停动作复用现有移动能力，不创建第二标签。DSH 标签只按同源且属于 DSH 应用页的 URL 识别，同端口的接口与插件面板页面不视为 DSH 入口，不被复用、移动或随重启/卸载关闭（见 [ADR 0035](../../adr/0035-dsh-port-conflict-confirm-and-recovery-toast.md) 修订）。

### 配置与安全边界（历史）

- **Profile**：共享浏览配置文件默认开启，中心和面板共享默认 UDF；关闭则中心独占独立 UDF，静默抓取一直独立。创建时快照，重启沿用；共享默认 UDF 的主题走每 WebView CDP，独占目录可原生同步。修改前实测 `prefers-color-scheme` 和宿主控件；设计见 [ADR 0001](../../adr/0001-browser-udf-isolation.md)，外部取证见[调研](../reviews/browser/webview2-profile-and-events.md)。
- **Sandbox 与回收**：本地 `file:` 页及静默页不注册 wry IPC handler，注入脚本仅从 http(s)上报。可见标签才开放 inspector，壳、静默与分隔条不开。默认浏览器画布不被全局着色覆盖，背景由 Profile 首帧适配；崩溃或隐藏需要按归属回收，处理晚到事件，不误杀池内其它属主。
- **WebView2 参数**：`webview2_args.rs` 的共享参数串是源，启动进程环境与 builder 共用；`tauri.conf.json` 的字面值由一致性测试锁定。部分参数只对特定 UDF 生效，不能跨环境拼接或沿用旧实测；定位页面崩溃先核对实际参数与环境归属。
- **默认浏览器接管**：Windows 以 HKCU 注册候选的 `http`/`https`/`.html` 关联，必须由用户在设置确认，不静默改默认；设置可见才轮询，状态读取离 UI 线程。关联已指向 Adlo 时“外部打开”选已装浏览器；再次启动经互斥量/管道转交主实例，不闪控制台。外部打开与内部中心打开是两个策略；见 [ADR 0053](../../adr/0053-default-browser-takeover.md)。
- **菜单与窄态**：菜单卡片默认仅纵向 overlay 滚动，横轴以省略或换行处理；嵌套子菜单展开不困住上层滚动。窄浏览器工具栏保留紧凑地址框与复制/收藏，页面落地保持最小可读宽度并允许外缘裁剪。形态归 [设计系统](../../design-system/README.md) 与 [ADR 0038](../../adr/0038-browser-menu-devtools-and-cleanup-scope.md)。

### 元数据、清理与宿主能力（历史语义，站点元数据/下载服务仍属当前后端）

- **站点元数据**：站点的后端镜像（有界成功缓存与失败墓碑）是持久化真源；前端镜像用于渲染。被动图标补齐和主动刷新语义分开，启动不批量预热隐藏 WebView；HTTP-only 不承担完整静默渲染才有的标题语义。事件 `EventLedger` 按 tab 维护短去重窗口和有界 favicon 缓存，销毁用 `forget_tab`；原生事件没有 SPA history，仍需最小上报脚本。见 [ADR 0020](../../adr/0020-site-icon-mirror-and-bookmark-snapshot.md)、[ADR 0021](../../adr/0021-site-meta-failure-tombstone-and-alias-backfill.md)、[ADR 0033](../../adr/0033-on-demand-site-metadata-and-explicit-refresh.md)。
- **插件自动注入**：以活跃插件列表过滤，再请求 `{url, ids}`；空集合零取脚本工作。返回经当前 tab、URL 与激活状态复核，导航后丢弃旧页结果；单 id 不可读/不可用按 id 隔离。插件不直接获得原生 WebView 能力。
- **清理回执（CDP 契约）**：本站 Cookie 通过 CookieManager 全量枚举再按 host/父域筛选；全清用 `Network.clearBrowserCookies`。本站缓存用 `Storage.clearDataForOrigin`，不包含 HTTP 缓存；全清才用 `Network.clearBrowserCache`。平台回调经 `CleanupDone`，收件层超时/失败不能报成功；清理后只重载目标标签。见 [ADR 0038](../../adr/0038-browser-menu-devtools-and-cleanup-scope.md)。
- **下载**：历史记录是卡片骨架，状态刷新抓文件存在性；新下载/重下、默认路径迁移和部分失败必须保持记录一致。迁移拒绝对在途/暂停的搬移，只搬历史指向的已完成文件且保留其它文件；见 [ADR 0039](../../adr/0039-download-card-file-state-and-migration.md)。
- **背景与系统媒体**：应用数据根托管背景素材，浏览器存对象 URL；一个隐藏主视频为多显示面解码镜像，隐藏仍可无声播放。SMTC 和本地预览/浏览器标签共用源仲裁，不同来源同级轮播；更新源/按钮路由由当前事件负责，不用前台标签误代后台播放。

### 限制与取证（历史）

iframe 受 `X-Frame-Options`/CSP/跨源限制；完整子 WebView 生命周期与本地扩展属于桌面。原生事件无法替代历史包装；跨 UDF 不天然共享登录态，Cookie API 可编程复制也不等于现有能力已有同步方案。`#4920` 和宿主指纹研究仅作取证，见 [身份与隔离](../reviews/browser/webview2-tauri-identity.md)、[Profile 与原生事件](../reviews/browser/webview2-profile-and-events.md)。运行诊断见 [会话取证](../../agents/session-evidence.md)。
