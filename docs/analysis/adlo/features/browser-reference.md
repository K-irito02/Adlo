# 浏览器源码参照

本页是源码入口，不重复 [内置浏览器架构](../../../architecture/current/builtin-browser.md) 中的安全/生命周期契约。外部平台证据见[调研归档](../../../architecture/reviews/browser/README.md)。

| 层次 | 从哪读 | 问题定位 |
| --- | --- | --- |
| Rune 浏览器面板 | `adlo/rune-app/src/browser.rs` + `lib.rs` 中 browser 状态字段 | 本地 socket 客户端、`hello`/`open_tab`/`navigate`、`cpu_frame`/`tab_update`、书签/历史/站点规则/CDP 账本与截图 |
| CEF 引擎 sidecar | `adlo/browser-engine/src/`（`main.rs`、`cef_runtime.rs`、`server.rs`、`wire/`、`browser_data.rs`、`downloads.rs`、`extensions.rs`、`shared_texture_readback.rs`） | 本地 socket 线协议、OSR 帧（D3D11 回读为 `cpu_frame`）、下载/扩展 CRX3、书签/历史/站点规则、CDP 执行 |
| 服务端与元数据 | `adlo/crates/server/src/handlers/` 的浏览器/标签/站点数据处理；`adlo/crates/browser/src/` 的站点缓存与持久化 | 服务端路由、站点元数据缓存与下载记录；Web 端 iframe 降级 |
| 平台与发布 | `adlo/crates/adl-env/src/providers/cef.rs` 与 `adlo/scripts/package-browser-engine.mjs` / `fetch-cef-build.mjs` | CEF 宿主托管安装、必需文件校验、引擎发布链 |
| 历史 WebView2/Tauri 接线 | [历史记录](../../architecture/current/builtin-browser.md#历史记录webview2-宿主边界迁移前) | 仅供追溯；模块已删除，不作为当前入口 |

## 标签、书签和元数据的查阅顺序

先用 `rune-app/src/browser.rs` 的 `BookmarkView` / `HistoryView` / `SiteRuleView` 与引擎 `browser_data.rs` 确认身份与持久化形状，再按调用进入 `lib.rs` 的面板事件消费与 `CEF` `TabUpdate` 处理。历史数据与重定向是事件生命周期约束，站点图标为可回补的派生信息；失效的缓存不应当作 URL 迁转来源。用户点开正文与页面自身弹出窗口经过不同入口，全屏/缩放/后台控制也不共享一个原生 toggle。

新 API/路由按 [IPC 清单](../../../development/adding-an-ipc-domain.md) 同时接线，现有 name、参数与返回值直接从接口或实现取，不在索引中列旧形式。清理与站点权限边界按[内置浏览器](../../architecture/current/builtin-browser.md)核对。
