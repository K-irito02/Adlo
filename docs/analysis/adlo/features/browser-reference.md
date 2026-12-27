# 浏览器源码参照

本页是源码入口，不重复 [内置浏览器架构](../../../architecture/current/builtin-browser.md) 中的安全/生命周期契约。外部平台证据见[调研归档](../../../architecture/reviews/browser/README.md)。

| 层次 | 从哪读 | 问题定位 |
| --- | --- | --- |
| 原生浏览器 | [crates/browser/src/](../../../../adlo/crates/browser/src/) 的 `browser_pool`、`browser_webview`、`browser_navigation`、事件与清理模块 | 并发、尺寸、句柄、导航重排、清理回执；`EventLedger` 专门处理去重和短缓存，不替代持久元数据层 |
| 壳层接线/窗口 | `src-tauri/src/commands/browser*.rs`、setup/state，及 `src-tauri/src/webview2_args.rs` | 实际 expose/spawn 边界、应用窗口与子页的 inspector 差异；同名函数在 server/browser crate 时应按调用链判归属 |
| HTTP/WS 与元数据 | `crates/server/src/handlers/` 的浏览器、标签与元数据处理；`frontend/dev/previewWorkspaceService`；`crates/browser` 的站点缓存实现 | 服务端路由、可回退/不可回退、前端内存缓存与 SQLite/JSON 持久层区分 |
| IPC 与返回类型 | `frontend/src/shared/ipc/browser.ts`、`workspace.ts`、`download.ts`、`mediaSession.ts`（以现行域文件按名查找）；对应 Tauri/preview/http/mock 实现 | 导入、复制、下载与历史操作跨多个接口；没有一种单一 IPC 名称可代表全部导航 |
| 状态和显示 | `stores/slices/browser*.ts`、`actions/browser*.ts` 与 `stores/persisted/registry.ts`；`features/browser/`、`features/bookmarks/`、`features/browser-tree/` | 标签、书签、传输与目录身份分开，打开路由、音频、缩放由独立 owner 控制 |
| 平台接入 | `features/browser/` 的 hook 与组件里按 `useBrowser*`/`useWebView*` 定位；`frontend/src/app/utils/` 的 `systemMedia*` 等实际文件；`src-tauri` 的外部打开、单实例、背景与拖放实现 | 浏览器显示面与主应用 UI 不共享 profile/localStorage 假设，文件/URL 外开策略明确 |

## 标签、书签和元数据的查阅顺序

先用 [标签与书签模型](../../../../adlo/frontend/src/app/features/bookmarks/)及 IPC 的定义确认 id 的身份，再按调用进入 `browserTabsSlice`、书签或文件夹分支和显示组件。历史数据与重定向是事件生命周期约束，站点图标为可回补的派生信息；失效的缓存不应当作 URL 迁转来源。用户点开正文与页面自身弹出窗口经过不同入口，全屏/缩放/后台控制也不共享一个原生 toggle。

新 API/路由按 [IPC 清单](../../../development/adding-an-ipc-domain.md) 同时接线，现有 name、参数与返回值直接从接口或实现取，不在索引中列旧形式。跨 UDF/带缓存清理的能力按[隔离与清理](../../../architecture/current/builtin-browser.md)核对；当前不证明某版本存在未修缺陷时，用仓库回归及上游 issue 验证。
