# 19 — R5 浏览器与中心浏览器

- [x] R5a 真实 CEF OSR 垂直切片：恢复适配 `browser-engine`（cef feature 可选、默认快编）、监督器/本地 socket、`/api/v1/browser/*` + 二进制帧、Rune `Pixels` 中心/右侧浏览器、地址/导航/关闭/尺寸、缺 CEF 真实错误、本地 HTTP live 证据
- [x] R5b 新标签页：快捷入口/本地端口/背景媒体
- [x] R5c 导航与页面输入/剪贴板：搜索/地址规范化、导航历史、标题/URL、真实 favicon（CEF `on_favicon_urlchange` + 真实 HTTP fetch/cache + Rune 渲染，失败保留 fallback；Round 29）、页面输入与 IME/剪贴板；真实 CEF live `r5c-*` 与 `r5c-browser-favicon-real-api.json`
- [ ] R5c 旧版扩展能力：`init_script`/SPA fallback、缩放/静音、Cookie/缓存清理与站点权限、description/site-name 等额外站点元数据、SVG/JPEG favicon 仍为残差（不伪造）
- [x] R5d 导航器/书签/历史：树/列表/搜索、拖拽、书签文件夹与导入导出、历史保留/去重
- [x] R5e 下载：面板/进度/暂停/恢复/取消/重下/打开定位/设置与路径迁移（Round 29 真实 CEF `DownloadItemCallback` 控制与慢速流 live；redownload 复用原记录）
- [ ] R5e 跨会话 Range/ETag 续传与边界：当前 pause/resume/cancel 依托活动 CEF 下载回调生命周期；取消要求 `InProgress`，`can_resume` 未由 engine wire 上报；跨重启 Range/ETag 续传未实现
- [x] R5f 浏览器设置与生命周期：默认浏览器、下载偏好双向同步与重置、非活动标签挂起/白名单真实调度、外部打开 `--adlo-open` 与 `browserDefaultOpenLocation`、`linkOpenMethod` 默认链接路由（Round 29）
- [ ] R5f 共享/独立 per-tab profile 运行期切换（当前 CEF 单一共享 profile，`browserShareProfile` 控件已禁用并显示不可用说明）、Agent link intercept/运行期 hook（CEF 无站点规则/点击前拦截钩子，控件已禁用并说明）等旧版扩展
- [x] headless 场景/golden、适配器/契约/Rune 测试与 ledger F-15 登记（Round 28：55 scene/120 golden；Round 29：真实 CEF 下载控制、favicon、挂起/链接路由测试与 live）
- [ ] 旧版 R5 页面 CDP 基线（可选；oracle 现有 R0/R1/R4 基线，Round 28/29 未采集旧版 R5–R8 页面）

- Round 28（2026-01-02）：保存标签恢复、书签 HTML 导入/导出、导航器 tabs/bookmarks/folders 拖拽重排与嵌套、DSH loopback 认证 URL 解析、导航器/下载/书签/设置等 19 个 headless 场景与 40 张 golden；真实 CEF 字符输入/剪贴板/下载已修复并留 live 证据。残差：favicon/站点元数据缓存、下载 pause/resume/cancel/redownload 保持真实 Unavailable、非活动标签挂起/共享 profile/Agent hook/默认链接路由见 ledger Round 28。

- Round 29（2026-01-02）：真实 CEF 下载控制 pause/resume/cancel/redownload 与慢速流 live（`r5e-browser-download-{pause-resume,cancel,redownload}{,-light}-live.*`）、真实 favicon 链路与 live（`r5c-browser-favicon-real-api.json`）、adapter 非活动标签挂起调度/白名单/恢复、`--adlo-open`/默认打开位置/`linkOpenMethod` 路由、共享 profile 控件因 CEF 单 profile 禁用并说明。残差见上方未勾选项与 ledger Round 29（额外站点元数据/部分 R5c 扩展、SVG/JPEG favicon、跨会话 Range/ETag 续传、per-tab profile、Agent hook、旧版 R5–R8 CDP 基线；下载控制回调状态时序与 `can_resume` 边界）。

规格见 `../r5-browser-spec.md`。
