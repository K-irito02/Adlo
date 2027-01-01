# R5 浏览器 / 中心浏览器 / 新标签页规格

## 基线事实与架构修正

- 旧版 `slot-2` 的浏览器是 Windows/Tauri **WebView2** 子视图（`crates/browser` 依赖 `webview2-com`、Tauri 命令），旧 `crates/server` 没有 `/api/v1/browser/*` 路由。
- 新架构按 ADR 0009/0010 使用 **CEF**，不恢复 WebView2。旧版仅作行为与视觉 Oracle；WebView2 代码不直接移植。
- 备份目录中已有可工作的 CEF OSR 引擎原型（`browser-engine`）与 Rune `Pixels` 渲染证明；R5a 优先恢复/适配该引擎并纳入 `adlo` 命名与边界。
- 旧版原生子视图遮挡规则由 OSR `Pixels` 自然合成解决；无障碍树与旧 localStorage 迁移属于有意差异/独立议题，须登记 ledger。
- 旧版 CDP 无法截取 WebView2 子视图页面像素，浏览器外壳/几何/样式用 CDP 采集，真实页面用本地确定性 HTTP 服务做 live 证据。

## 目标

右面板与中心区共享真实 CEF 浏览器会话，支持中心浏览器标签、新标签页、地址/导航/标签、书签/历史/下载、浏览器设置、原生视口 bounds/可见性与真实错误态，不伪造页面。

## 交付切片

- **R5a 真实 CEF 垂直切片**：恢复 `browser-engine`（默认无 CEF feature 可快编，`cef` feature 可选）+ `fetch/assemble/package` 脚本；`adlo-adapters` 监督器与本地 socket 客户端（帧 BGRA→RGBA，仅保留最新帧，清理子进程）；协议与 `/api/v1/browser/{state,tabs,navigate,back,forward,reload,stop,focus,close,resize,frame}` + `/api/v1/events` 轻量事件；Rune `features/browser` 以 `Pixels` 渲染真实帧，launcher “打开浏览器”、右侧 Browser 工具、中心 `CenterTabKind::Browser`、标题/地址/加载态/关闭与尺寸同步。缺 CEF 明确不可用错误，不伪造页面。
- **R5b 新标签页**：快捷入口增删改/排序/打开；本地端口扫描/手动端口/详情/复制 PID/DSH 认证 URL 路由；自定义背景（静态/视频/适配/音量/持久化）。
- **R5c 导航与元数据**：地址/搜索规范化与搜索引擎管理；返回/前进/刷新/硬刷新/停止/缩放/静音；`init_script`/`spa_fallback` 注入与 `target=_blank`/新窗口路由；标题/favicon/音频/页面元数据缓存；Cookie/缓存清理与站点权限；输入（鼠标/滚轮/键盘/IME/剪贴板）。
- **R5d 导航器/书签/历史**：打开标签、书签目录/列表/搜索、工作区/自定义/历史树；拖拽排序/移动；书签/文件夹增删改/删除确认/导入导出（Netscape HTML，10MB）；历史去重/SPA 合并/保留期。
- **R5e 下载**：下载弹层/搜索/排序/进度速度 ETA/状态/暂停恢复取消/重下/打开与定位/删除记录与文件/清空历史；auto/ask 模式、默认路径、迁移与磁盘检查；范围续传/ETag。
- **R5f 浏览器设置与生命周期**：默认浏览器（Windows 注册/状态/打开默认应用/打开位置）、共享 profile、非活动标签挂起与白名单、下载设置；外部打开路由、媒体状态、插件内容脚本/翻译注入、Agent 链接规则与页面覆盖层。

## 后端接口与边界

- `browser-engine` 独立进程/本地 socket，默认构建不要求 CEF；`adlo-adapters` 管理进程与 socket，`adlo-server` 提供 `/api/v1/browser/*` 与事件；Rune 不直接持有多媒体/进程资源，WS 广播绝不携带像素。
- 帧接口返回原始 RGBA `application/octet-stream`，过期 `frameId` 返回 204；`/api/v1/events` 发送 `browser.state.changed`/`browser.tab.updated`/`browser.tab.closed`/`browser.frame.updated`（仅元数据）。
- 浏览器状态持久化迁入服务端 ui-state/config，不依赖旧 localStorage；旧数据迁移缺口如实登记。
- CEF 分发目录/版本方案须与 `adlo-domain` 的环境基线一致（当前 `CEF_BASELINE=158.1.0`，备份引擎 `158.0.7-77`，实施时统一并更新测试/文档）。

## 验收与证据

- 旧版浏览器外壳/设置/菜单/弹层 CDP 基线落 `docs/parity/oracle/browser-*-old-{light,dark}.{png,styles}` 与 `r5-legacy-browser-cdp.txt`。
- 适配器假引擎 socket 单测、服务端真实进程契约测试、引擎原 49 项测试、Rune reducer/渲染测试。
- headless 场景/golden：`browser-newtab`、`browser-panel`、`center-browser`、`browser-settings`、`browser-downloads`、`browser-import/export` 等亮暗图；无 CEF 时允许明确不可用态，不伪造页面。
- live：本地确定性 HTTP 服务 + 真实 CEF，验证打开浏览器、导航、标题/URL、返回/前进/刷新/停止、尺寸、关闭、覆盖层在帧之上、缺 CEF 错误；证据 `r5a-browser-live-*` 与全量 check 日志。

## 残差与有意差异

- OSR 位图不暴露 WebView DOM 无障碍树（登记限制）。
- 旧 WebView2 页面侧行为（init_script/下载完整续传/权限/媒体/插件注入）需在 CEF 引擎补齐，逐项登记。
- CEF 沙箱/进程清理/性能（共享纹理、损坏区域、帧确认）为后续收口项；R5a 先保证真实可用与进程卫生。

## 已交付（Round 27）

- **R5a**：`adlo/browser-engine` + `adlo-adapters::browser` CEF 监督器/帧解码 + `/api/v1/browser/*` 路由/轻量事件 + Rune `Pixels` 中心/右侧浏览器宿主；真实 CEF live `r5a-browser{,-light}-live.*` 渲染 “Adlo R5 OSR”。
- **R5b**：`UiState.browser` 新标签页快捷/本地端口/背景图与 `/browser/ports/{scan,details}` 真实端口探测，Rune landing 页与弹层。
- **R5c**：页面指针/滚轮/键盘/IME/焦点转发（协议 + 适配器 wire + 服务端路由 + Rune frame 交互/有序输入队列）。
- **R5d**：书签/文件夹/历史/搜索引擎持久化与路由、右侧导航器 tabs/bookmarks/history/search 与搜索源/星标/文件夹对话框。
- **R5e**：下载账本/parser/events、`/browser/downloads/*` 路由、面板/中心下载弹层/进度/设置/缺失文件与错误态；引擎暂无暂停/续传 wire 时如实返回不可用。
- 测试与门禁：`r27-full-check.log` 全绿（82 golden、36 smoke、协议 24、适配器 268、协议/服务端/Rune 278）。残差见 `feature-ledger.md` Round 27（DSH auth token/视频背景/favicon/页面剪贴板/Range 续传/导入导出 UI/拖拽/跨重启恢复/搜索源探测等）。
