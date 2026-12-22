# 自动性能遥测与长时卡顿排查交接文档

> 撰写时间：2026-12-18 21:54:29（slot-1 工作树）
> 更新：2026-12-18 P4 审查完成（R1 backend rev3 / frontend rev5、R2 双 scope rev3 均零问题；完整门禁 218 文件 / 2288 用例通过）；本文与进度文件同步。
> **2026-12-20 状态变更（ADR 0056）/ 2026-12-23 修订（ADR 0060）**：自动性能遥测在本地测试构建中**默认开启**（构建期默认标记，无需启动参数）；开发预览仍默认关闭，需显式请求（`ADL_PERF_TELEMETRY=1` 或 `--perf-telemetry`）才启动；正式发布仍编译期关闭能力。已修复 `stopPerfSampling` 未释放 observer/lag timer（B-12）；`window.__adlPerf` 手动入口、有界 `PerfLog` 与预览路由保留；v0.1.7 及以前已生成的 `perf-logs-*.jsonl` 不自动删除。
> **2026-12-22 追加**：终端迁移到 libghostty-vt 后，`PerfSample.terminals` / `terminalRate` 新增输入、焦点、IME 组字、resize、画布重设、渲染器类型/几何、降级与 WS/协议错误诊断字段（§3 表已更新），便于本地长测后 Agent 直接读 `perf-logs-*.jsonl` 定位输入失效、尺寸拉伸与渲染回退。
> 状态声明：以下结论在撰写时成立；分支、提交、文件行号与运行状态可能已变化。开始调查前先核对：`git status --short && git log --oneline -5`，并通读 [进度文件](../root-cause-to-close/2026-12/progress-2026-12-18-202344.md) 与本轮 [进度文件](../root-cause-to-close/2026-12/progress-2026-12-20-213844.md)。

## 1. 这份文档解决什么问题

Adlo 长时间使用后出现**整体 UI 变慢 / 鼠标悬停反馈动效延迟**（例如鼠标已在第二个元素上，界面 hover 效果仍停在第一个元素），且其它应用仍流畅。此前 v0.1.6 的修复只落了终端输出合批/背压，长时退化根因当时未在真实使用中证实。

本轮做了两件事：

1. 重新审视并修复多条会随使用时长放大主线程/后台/内存/磁盘压力的路径（详见 §4）；
2. 新增**性能遥测**（2026-12-20 默认关闭，见 [ADR 0056](../adr/0056-perf-telemetry-off-by-default-local-opt-in.md)；2026-12-23 起本地测试构建默认开启，见 [ADR 0060](../adr/0060-local-test-build-autoperf-telemetry-default-on.md)）：本地测试构建默认每 10 秒采样，开发预览在显式请求时采样，异步写入按 2 小时切分、有界的 JSONL 日志，为后续真实长时复现留下时间序列证据；正式发布不自动采样、不落盘。

## 2. 自动遥测使用方式（本地测试构建默认开启；dev 按需显式开启）

- **默认策略**：正式发布构建由 `release.mjs build` 强制关闭自动遥测能力（编译期，`VITE_ADL_PERF_TELEMETRY_ALLOWED=0` / `VITE_ADL_PERF_TELEMETRY_DEFAULT=0`）；本地测试构建（`release:build:local`）写入默认开启标记（`DEFAULT=1`），每次启动无需参数即自动采样；开发预览允许能力但默认不启动；其它构建未设置能力时 fail-closed。
- **开启方式**：
  - 本地签名测试包：默认开启，直接从快捷方式或常规方式启动即可；需要临时停止采样可执行 `window.__adlPerf.stop()`。显式 `ADL_PERF_TELEMETRY=1` 或 `--perf-telemetry` 仍兼容。
  - 开发预览（dev）：本次启动显式请求 `ADL_PERF_TELEMETRY=1` 或 `--perf-telemetry`（只认 trim 后 `1` / 精确 flag；不持久化，下次启动需重新请求）。
  - 浏览器预览：`pnpm dev:preview -- --perf-telemetry`（或先设 `ADL_PERF_TELEMETRY=1`）；桌面开发：`pnpm dev:tauri -- --perf-telemetry`。
  - 链路：`main.rs` / `adl-server` 解析请求 → `RuntimeInfo.perfTelemetryEnabled` → `useAppStartup` → `startAutoPerfTelemetry`；前端要求当前构建允许能力（`DEV` 或 `VITE_ADL_PERF_TELEMETRY_ALLOWED=1`），本地测试构建在能力允许时默认启动，dev 仍需请求为真。
- **手动入口（所有构建可用）**：
  - `window.__adlPerf.snapshot()` 当前状态
  - `window.__adlPerf.start(ms)` / `stop()` / `reset()` / `samples()`；`start()` 显式开始采样与落盘，`stop()` 停止并释放采样/lag 定时器与 `longtask` observer（B-12，重复 stop 幂等）；重启应用不会自动恢复，除非再次 opt-in 或手动 start。`snapshot()` 不创建常驻定时器/observer。
- **落盘（桌面 release / dev，仅在启用或手动 start 时）**：
  - 实现：前端 `invoke('write_perf_telemetry', { line })` → Tauri 命令 `src-tauri/src/commands/app.rs::write_perf_telemetry`（async + `spawn_blocking`）→ `LogManager::append_perf_log` → `crates/adl-logging/src/perf.rs::PerfLog`。
  - 目录：`LogManager::log_dir()`——release 为 `<数据根>/logs/`（用户机器实测 `D:/Adlo-data/logs/`），debug 为仓库根 `.adl-logs/`。
  - 文件名：`perf-logs-YYYYMMDD-HHMMSS.jsonl`；时间戳为**本地时间 2 小时时间窗起点**（如 `20261218-200000` 覆盖 20:00–22:00）。
- **落盘（浏览器预览模式 dev:preview，仅在启用或手动 start 时）**：
  - 实现：`appPerfMetrics.ts` POST `/__adl_preview_api__/workspace/write-perf-log` → `adlo/frontend/dev/previewWorkspaceService/logging.ts::appendPerfLog`；路由在 `previewWorkspaceService/index.ts`。
  - 目录：`<app directory>/.adl-logs/`（`app-directory` 返回的根路径；本机预览实测落在工作树根 `.adl-logs/perf-logs-20261218-200000.jsonl`）。
- **滚动与上限（双端同口径）**：
  - 每 2 小时滚到下一个时间窗文件；
  - 单文件超 **16 MiB** 时在同窗口追加 `-pN` 分片（`perf-logs-YYYYMMDD-HHMMSS-p1.jsonl`）；
  - 启动时和每次轮转时清理旧文件，只保留最近 **12 个文件**（约 24 小时，最坏约 12 × 16 MiB 上限；实际 10 秒一条、大量会话时通常 < 数 MB）。
  - 每条样本追加后 flush，崩溃后仍能保留已落盘的最近样本。
- **旧文件清理**：v0.1.7 及以前版本已生成的 `perf-logs-*.jsonl` 不会被新版本自动删除；停止新增后可按需手动清理数据根 `logs/`（如 `D:/Adlo-data/logs/`）或浏览器预览 `<app dir>/.adl-logs/` 下的 `perf-logs-*.jsonl`。
- **安全/隐私**：样本只含运行时数字计数与会话/终端计数，不包含 URL、文件内容、标题文本或凭据。
- **失败策略**：写入失败只在前端告警一次（`[perf-telemetry] write failed`），不阻塞采样与界面；写操作在前端串行链上排队，不并发叠加 IPC。

## 3. 样本字段怎么读（排查入口）

进度文件 §2 定义样本类型 `PerfSample`（`frontend/src/app/utils/appPerfMetrics.ts`）：

| 字段 | 含义 | 排查判读 |
| --- | --- | --- |
| `at` / `uptimeMs` | epoch ms / 页面运行时长 | 对齐用户报告卡顿的时间点与运行时长 |
| `heapUsedMb` / `heapTotalMb` | V8 堆已用/已分配（Chromium `performance.memory`） | 长时间单调上涨不回落才是泄漏；锯齿为 GC；变大时结合 GC/长任务看是否停顿 |
| `domNodes` | `document.getElementsByTagName('*')` 数量 | 持续增长表示 DOM 累积（面板/树/终端/隐藏页面残留）；DOM 越大，全文档查询/布局越慢 |
| `longTaskCount` / `longTaskTotalMs` / `longTaskMaxMs` | 自页面启动/上次 `reset` 起的累计长任务（>50ms） | 累计是否随使用增长；`MaxMs` 是否越来越高 |
| `longTaskDeltaCount` / `longTaskDeltaTotalMs` / `longTaskDeltaMaxMs` | **本 10s 窗口内**新增长任务 | 看卡顿时间点所在窗口是否有长任务；单项 > 200ms 人眼会看到掉帧 |
| `eventLoopLagMs` | 1 秒定时器最近一次实际延迟 | 持续 > 50ms 说明主线程被长任务占住，和 hover 延迟最相关 |
| `maxEventLoopLagMs` | 本 10s 窗口内观测到的最大延迟 | 捕获两次采样之间的瞬时卡顿；注意窗口最小化/系统休眠恢复可能出现一次性 spike，需结合时间点判断 |
| `terminalRate` | 本窗口终端总量差分：`frameDelta/byteDelta/flushDelta` 与 `inputKeyDelta/inputTextCharsDelta/inputPasteDelta/resizeDelta/rendererResizeDelta/composingSkipDelta`、`intervalMs`、`framesPerSec/bytesPerSec/flushesPerSec`；首次样本为 `null`；看输出/输入/尺寸操作速率是否异常高，是否与卡顿窗口重叠 |
| `terminals.totals` | 全局累计帧数/字节/落地次数/最大 flush，以及输入按键/文本/粘贴/组字跳过、焦点增减、组字 start/update/end、resize 请求/画布重设、渲染器降级、协议/WS/error 帧计数；相邻样本差分观察长期速率，口径与判读见 [terminal-libghostty-vt-perf.md §3](./terminal-libghostty-vt-perf.md#3-性能与诊断遥测字段新终端链路口径) |
| `terminals.sessions[]` | 每会话 `frameCount/byteCount/flushCount/flushByteCount/maxFlushMs/lastFlushAt`、输入/焦点/组字/resize/画布重设计数、`rendererKind`、`cols/rows`、`viewportWidth/viewportHeight/dpr`、`cellWidth/cellHeight`、`lastInputAt/lastResizeAt/lastRenderAt`、`hidden`；输入不动查焦点/组字计数，画面异常查 rendererKind/几何字段，`hidden=true` 属预期且 `flushCount` 不应增长；关注残留会话计数 |

### 真实长时问题排查建议流程

1. 先读本仓库进度文件与本文，确认当时已修/未修清单，避免重复判读已知项。
2. 先确认本次采样已启动（本地测试构建默认开启；dev 需显式 `ADL_PERF_TELEMETRY=1` / `--perf-telemetry`，或手动 `window.__adlPerf.start()`）；默认关闭时不会新增 `perf-logs`。然后读取当前落盘日志：release 在 `<数据根>/logs/perf-logs-*.jsonl`（如 `D:/Adlo-data/logs/`）；按文件名排序取最近若干文件（最多 12 个，每文件 2h；旧版遗留文件也可能在此，但不自动删除）。若用户仍开着应用且采样已启动，也可在调试端口或控制台用 `window.__adlPerf.samples()` 取内存 2h 样本。正式发布包没有自动遥测能力，仅可手动 `window.__adlPerf`。
3. 对齐时间线：找用户体感卡顿的本地时间，定位对应 `at` 的样本与前后若干样本：
   - 优先看 `maxEventLoopLagMs` / `longTaskDelta*` / `longTaskMaxMs`：是否有主线程阻塞；
   - 看 `heapUsedMb` / `domNodes`：是否运行越久越高（泄漏/DOM 累积）；
   - 看 `terminalRate` / `terminals.sessions[].frameCount/maxFlushMs/hidden`：是否终端输出洪峰/隐藏会话/渲染停顿；
   - 对比空闲窗口与操作窗口，区分应用放大 vs 机器资源竞争（全量构建等）。
4. 需要实时深度取证时：
   - 桌面：按 `docs/agents/session-evidence.md` 用 `dev:status` + `ui-probe --attach` / `cdp-eval.mjs`（发布版可用 `ADL_WEBVIEW_DEBUG_ALLOW_RELEASE=1` + `ADL_WEBVIEW_DEBUG_PORT=<port>`，但自动遥测不需要这些）；
   - 浏览器预览：`pnpm --dir adlo run dev:preview`（slot-N 稳定端口，如 slot-1=5174），再 `ui-probe --url ... --wait-for "#app .adl-shell"`。
5. 确认根因后按 `root-cause-to-close` 走 P0–P6；若是新需求再走 Matt 流程。

> 旧版手工采样手册（仍可用于 `window.__adlPerf` 语义与基线数字）：[v0.1.6-terminal-perf-test.md](./v0.1.6-terminal-perf-test.md)。旧手册写的是“手动调用 start”；2026-12-18 至 2026-12-19 期间自动采样默认开启，2026-12-20 起（ADR 0056）默认关闭、仅本地/dev 显式 opt-in；**2026-12-23 起（ADR 0060）本地测试构建默认开启、dev 仍显式 opt-in、正式发布仍关闭**，且 `start/stop/samples` 仍保留。

## 4. 本轮审视分析调查的结论摘要

完整根因/修复/验证记录见进度文件：`docs/root-cause-to-close/2026-12/progress-2026-12-18-202344.md`。核心结论：**长时 hover 卡顿是多路径累积放大，不是单点泄漏**。

### 已修（代码落点）

**前端（`adlo/frontend/src`）**

- **hover 主线程扫描**：`shared/overlayManager.ts` —— 原先 tooltip 的 `data-state/style` 变更触发全文档 18 选择器 `querySelectorAll` + 每订阅者重复 `getBoundingClientRect/getComputedStyle`；现在 MutationObserver 先过滤无关变更（忽略 `.tooltip` 子树等），每批只查询一次并共享浮层矩形。回归：`shared/__tests__/overlayManager.performance.test.ts`。
- **隐藏着陆页后台开销**：`browser-landing/backgroundVideoStage.ts` —— 无可见活动 surface/窗口隐藏时停止 rAF 并暂停主视频；恢复可见才 play+重启循环。`useBrowserSuspendScheduler.ts` 常驻运行（面板切走/折叠仍销毁闲置后台 WebView，per-tick 清理关闭 tab 的激活时间戳）；`useBrowserWebView.ts` 调用点同步。
- **终端生产热日志**：`terminalPtyRuntime.ts` 的 `output.chunk` 仅 DEV；`terminalXtermPool.ts` 的 `output.flush` 发布版仅记录 ≥50ms 慢 flush。降低 `debugLogCollector` 高频输入与整表 IPC 落盘。
- **`siteMetaCache` 有界+索引**：`app/utils/siteMetaCache.ts` 新增 `SITE_META_MAX_ENTRIES=1200`、`SITE_META_MAX_FAVICON_CHARS=16MiB`（FIFO 逐出并通知），新增 `originToKeys` 索引消除 `findCanonicalOriginEntry` / `isSiteMetaResolvedForTree` 的 `new URL()` 线性扫描。`getSiteMetaCacheStats()` 增 `faviconChars`。回归：`app/utils/siteMetaCache.performance.test.ts`。
- **其他模块级缓存上界/清理**：`faviconDisplayCache.ts`（8MiB 字符上限）、`favicon.ts`（preloadCache 512 条）、`faviconSelfHeal.ts`（尝试表/domain 表 2000 键 FIFO）、`notificationSlice.ts`（通知 100 条）、`useBrowserPageMeta.ts`（`titleSourceRef` 关闭 tab 清理）、`useWebViewLifecycle.ts`（关闭 tab 清 `tabUrlMapRef`/`pageReadyRef`/revealTimers）。
- **搜索/watcher 重复放大**：`searchActions.ts` 移除重算后重复的 `fetchGitStatus`/`refreshAllWorkspaceTrees`；文件面板隐藏（非 files 工具或右栏折叠）时跳过隐藏搜索重算；`useFilesPanelProps.ts` 在返回文件面板时补一次 `refreshSearchResults()`。
- **隐藏 TUI WebGL 释放**：`components/terminal/XtermTerminal.tsx` —— host 不可见/窗口隐藏时释放 WebGL，恢复可见按当前 buffer 重建；卸载清理释放。回归：`XtermTerminal.resizeGuard.test.tsx`。
- **Changes 树 hover 预取**：`editorActions.ts` 同一时刻只允许一个预取在途；只缓存 base+current ≤256KiB 的轻量预览；`useChangesActions.ts` hover 延迟 150→250ms。回归：`editorSaveActions.test.ts`。
- **常驻轮询/宽选择器**：`SystemMonitorPanel.tsx`/`ClipboardHistoryList.tsx` 增加 `active`（左栏折叠时 `LeftSidebar` 传 false 不轮询）、系统监控增加 `document.hidden` 暂停；`useBrowserSystemMedia.ts` 改 `useAppStore.subscribe` diff（避免 App 随 browserTabs 重渲染）；`FileNavigatorShell.tsx` staleCount 改 prop + `useMemo`。回归：`SystemMonitorPanel.performance.test.tsx`。
- **通知与终端恢复（R1 补修）**：`notificationSlice.ts` 100 条裁剪后校验 `activePopupId` 是否仍在保留列表，被挤出时静默置空/非静默重指向新通知；`XtermTerminal.tsx` 在 `hostVisible` 与文档 `visibilitychange` 恢复可见后重建 WebGL 并延迟 refit（`TERMINAL_RENDERER_REFIT_MS` 后再测一次）；`appPerfMetrics.ts` 预览写失败只告警一次且后续采样继续。回归：`notificationSlice.test.ts`、`XtermTerminal.resizeGuard.test.tsx`、`appPerfMetrics.telemetry.test.ts`。

**后端（`adlo/crates` / `adlo/src-tauri`）**

- **日志热路径**：`crates/kernel/src/events.rs` EventBus 不再 `debug!(?event)` 输出完整事件，改为 kind+FilesChanged 路径计数/overflow；`crates/adl-logging/src/manager.rs` 终端日志改为按 200ms 批量 flush（首次事件立即 flush、BufWriter 满自动 flush、退出补 flush），取消每事件 Drop flush。
- **silent WebView 全局表泄漏**：`crates/browser` 导出 `cleanup_audio_handler` / `cleanup_history_dedup`；`destroy_silent_webview` 与 `BrowserManager::destroy_tab` 清理 `HANDLER_STORE` / `LAST_HISTORY_URL`。
- **下载监控线程**：`download_manager.rs::get_record` 公开单条查询；`browser_webview_setup.rs` 进度监控按 id 单行查询（不再每 500ms 扫全表），记录消失即 break 结束线程，非 cosmetic paused 休眠 2s 降频。
- **同步 Tauri 命令移出主线程与浏览器串行化**：`AppState.browser_manager` 改 `Arc<BrowserManager>`；`commands/browser.rs` 的标签/导航/历史/缩放/静音/颜色/代理拦截/站点元数据写等命令经 `BROWSER_CMD_LOCK` FIFO 串行 + `spawn_blocking`（含 site_meta clear/upsert/remove 与 redownload 的 navigate），`commands/download_commands.rs` 的 list/clear/delete/remove/check_disk_space 与 pause/resume/cancel/redownload 等转 async、id 查询改 `get_record`；`commands/storage.rs` 的 tree_cache stats/options/clear 转 async。robots/cooldown 表加过期 retain + 上限淘汰（2000 / robots 500）。
- **下载监控健壮性**：`browser_webview_setup.rs` 按 id 单行查询、记录不存在才退出、paused 非 cosmetic 休眠 2s、fallback 也区分 DB 错误（告警重试不退出），重复下载写回 `last_record_id`；`download_manager.rs::get_record`/`get_record_optional` 区分无行与 DB 错误。
- **git watcher**：`crates/workspace/src/watch.rs` 回调入队前先按 filter 丢弃无关事件；git meta watcher 改顶层 `NonRecursive` + 仅 `refs/logs/rebase-merge/rebase-apply` 递归，不再监听整个 `.git`（避免 objects 事件风暴）。
- **WS 空闲/写超时**：`crates/server/src/ws_workspace.rs` 读循环 90s 无入站超时（半开连接收尾），sender 单帧写 10s 超时。
- **新增自动遥测基础设施**：`crates/adl-logging/src/perf.rs::PerfLog`（2h/16MiB/12 文件）、`LogManager::append_perf_log`；`src-tauri/src/commands/app.rs::write_perf_telemetry`；`src-tauri/src/main.rs` + `permissions/digital-life.toml` 登记；预览侧 `logging.ts` + `index.ts` 路由。

### 记录未修 / 保留项（有据保留，排查时可先不怀疑）

- `debugLogCollector` 的 `Array.shift` O(1000)：微秒级且 `window.__dlDebugLogs` 是暴露的活数组 API；高频生产 `console.debug` 源头已移除。
- Rust `PageMetaService.memory` 未额外设上限：避免前端已删/历史保留旧站点图标被随机淘汰；前端镜像已双上限、silent WebView 全局表泄漏已修，后续如内存仍涨可做 LRU/磁盘策略。
- 默认 `terminal-logs`（debug 日志）会话内不按大小切分：本轮只新增 `perf-logs` 滚动；实测默认 server 日志约 414 KiB/1.5h，留待后续日志治理。
- PTY 输入队列无界（`rust_pty_impl.rs`）：正常输入量小，强加有界会丢输入或阻塞写，留待单独背压设计。
- `/ws/workspace` 空闲/写超时无自动化单测（需真实 WS 定时器），由连接冒烟/真实使用覆盖。
- 桌面 `write_perf_telemetry` 实机日志：2026-12-20 已验证浏览器预览默认关闭（samples 0 / 无 `perf-logs`）、`--perf-telemetry` 显式开启（runtime `perfTelemetryEnabled: true`、samples 1、写 `.adl-logs/perf-logs-20261220-220000.jsonl`）；本地签名包安装后的桌面实机落盘留待用户按需 opt-in 验证。

## 5. 本轮已验证证据（撰写时）

- **真实浏览器预览自动遥测**：`pnpm dev:preview`（slot-1 端口 5174）→ `node adlo/scripts/ui-probe.mjs --url http://127.0.0.1:5174 --wait-for "#app .adl-shell" --eval-json "({samples: window.__adlPerf?.samples?.().length ?? -1, hasApi: !!window.__adlPerf})"` 返回 `{"samples":1,"hasApi":true}`；生成 `slot-1/.adl-logs/perf-logs-20261218-200000.jsonl`（411 B，1 行 JSONL，含新字段）。已 `dev:stop`。
- **P4 审查门控**：`node adlo/scripts/check-review-gate.mjs --phase exit --dir .review-diffs` → `[review-gate] OK (P4 exit: R1 zero backend@rev3, frontend@rev5; R2 zero backend@rev3, frontend@rev3)`。R1/R2 各轮修复项与测试缺口保留理由见进度文件 P4 段。
- **最终门禁（P4 退出前）**：`pnpm --dir frontend run check:changed -- --base merge-base` OK（40 changed source files；vitest related 218 files / 2288 tests passed；Rust fmt/clippy(`-D warnings`)/affected crate lib tests/`cargo test -p adlo --bins` 通过；eslint/prettier/typecheck/typecheck dev 通过；总耗时 275.6s）。
- **Rust 专项**：`cargo test -p adl-logging` 37 passed（PerfLog 3 + manager append 1 + 既有）；`cargo test -p adl-workspace --lib watch` 13 passed；`cargo test -p adl-server --lib ws_workspace` 5 passed；`adl-browser` 161+ / `adl-kernel` 102 passed；`serial_browser_cmd_preserves_arrival_order` 通过。
- **红测→绿测**：`overlayManager.performance.test.ts`、`backgroundVideoStage.performance.test.ts`、`searchActions.performance.test.ts`、`siteMetaCache.performance.test.ts`、`XtermTerminal.resizeGuard.test.tsx`、`SystemMonitorPanel.performance.test.tsx`、`appPerfMetrics.test.ts` / `appPerfMetrics.telemetry.test.ts`、`notificationSlice.test.ts`（详见进度文件 P3/P4 段）。
- **当前进度文件状态**：P4 审查已完成且零问题、P5 文档已同步（含 ADR 0055、知识库与交接文档）；待 P6 清理/提交后运行 `release:build:local` 构建同版本 v0.1.7。最终 hash 与构建包路径见进度文件 / git log / `Adlo-builds`。

## 6. 下次接手建议

- 先 `git status --short && git log --oneline -10`，再读 `docs/root-cause-to-close/2026-12/progress-2026-12-18-202344.md` 的最终状态（是否已 P4/P5/P6、提交 hash、构建包路径与版本）。
- 若调查新的卡顿/变慢：按 §2–§3 从 `perf-logs-*.jsonl` 取时间线，对照 §4 的已修清单排除旧根因，再进入 `root-cause-to-close` P0（先紧反馈环，勿猜）。
- 若要修改遥测格式/滚动策略：双端需同步更新 `appPerfMetrics.ts`、`crates/adl-logging/src/perf.rs`、`previewWorkspaceService/logging.ts` 与 `docs/performance/`；修改后必须重跑真实预览落盘验证 + Rust PerfLog 测试 + 门禁。

### 建议加载技能（Skill 工具）

- `root-cause-to-close`：任何遗留卡顿/回归排查（P0–P6）与收尾门控。
- `codegraph-knowledge-graph`：定位符号/调用链/影响面（终端输出、OverlayManager、watcher 链、遥测命令等）。
- `run-project-surfaces`：启动桌面 dev / 浏览器预览 / 双端实例。
- `playwright-cli` / `desktop-e2e-wdio`：需要真实浏览器或桌面 WebView2 交互取证时。
- `domain-modeling`：如果遥测字段/滚动策略变成新的产品概念或 ADR 契约时（更新 GLOSSARY/ADR）。
- `handoff`：每次阶段交接前刷新本文件（重点更新“状态声明”、进度文件链接、最终提交/构建信息）。

## 7. 相关文件索引

- 旧性能实测手册：[v0.1.6-terminal-perf-test.md](./v0.1.6-terminal-perf-test.md)
- 终端架构与输出合批/调试入口：[../architecture/features/terminal.md](../architecture/features/terminal.md)
- 日志落点与模式：[../development/log-system-manual.md](../development/log-system-manual.md)
- 存储路径与多实例数据根：[../architecture/core/storage-locations.md](../architecture/core/storage-locations.md)
- 桌面取证方法：[../agents/session-evidence.md](../agents/session-evidence.md)
- 本轮进度/证据/未修记录：[../root-cause-to-close/2026-12/progress-2026-12-18-202344.md](../root-cause-to-close/2026-12/progress-2026-12-18-202344.md)
- 代码落点：`adlo/frontend/src/app/utils/appPerfMetrics.ts`、`adlo/frontend/src/shared/overlayManager.ts`、`adlo/crates/adl-logging/src/perf.rs`、`adlo/crates/adl-logging/src/manager.rs`、`adlo/src-tauri/src/commands/app.rs`、`adlo/frontend/dev/previewWorkspaceService/logging.ts`
