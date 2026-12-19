# 执行计划 · 2026-12-19 加深候选

> 状态真源：本文件 + [README.md](./README.md) 的状态表 + 进度文件 `docs/architecture/deepening/2026-12/progress-2026-12-19-195722.md`。按用户选定顺序推进，每完成一项跑该层验收并单独提交。
>
> 执行状态：12/12 已落地（初始提交见 README 状态表）；P4 双轴审查 R1/R2 已收口，P5/P6 记录见进度文件。

## 顺序与理由（若全选或按推荐顺序）

| 序 | 候选 | 理由 |
| --- | --- | --- |
| 1 | 04 标签 URL 身份键一处 | 用户可感知正确性最高（本地多端口标签标题互串 / 带 hash 丢标题），范围小（一个 utils/feature + 测试），先建立本轮绿色基线 |
| 2 | 03 浏览器 WebView 屏外隐藏 helper | 范围窄（一个 helper + 5 处调用 + 测试），修 about:blank 双宿主竞态；与 04 同属浏览器前端但文件不重叠 |
| 3 | 09 门禁测试计划 / tests 缓存共用 changed-set | 实测省 git spawn + 修复 CSS 样式锁路径真实 bug；工具链与前端互不交叠，便于用上一项跑通门禁 |
| 4 | 08 CDP 客户端共享 | 修 ui-probe 挂死 + 去 ~100 行重复；纯脚本 + fake socket 单测，独立 |
| 5 | 02 终端宿主可见性与渲染器归属 | 修残留 Map 条目 + rekey WebGL 归属，涉及 pool/XtermTerminal/测试；与 01 同域，先收生命周期再做预算 |
| 6 | 01 终端写节奏器在途解析预算 | 性能 / 资源核心项；需 fake hooks 与真实 perf 遥测复测；依赖 02 稳定的会话身份 / 清理口径 |
| 7 | 07 存储 DTO 与策略壳 / 服务端共用一份 | Rust 跨 crate 共享，行为零变化但有 parity 测试，适合在工具链 / 前端之后做 |
| 8 | 05 浏览器命令 per-tab FIFO | Rust + 异步锁 + 测试；与 06 同域，先定锁粒度再做缓存有界 |
| 9 | 06 站点元数据缓存有界策略 | 资源收益最大但需修订 ADR-0021 决定 3（墓碑口径），先 grilling / ADR 再实施 |
| 10 | 11 可见性轮询 primitive | 小范围前端 hook，修剪贴板隐藏挂载泄漏；依赖 01–09 稳定无交集 |
| 11 | 12 WebView 生命周期 effect 依赖 primitive | 前端性能，需 rerender 断言与真实浏览计数；可在 03 落地后共享同一浏览器测试形态 |
| 12 | 10 阻塞类命令 offload 统一 | 触达 download/storage 命令与 server 包装，需桌面真实阻塞复现/测量，放最后 |

> 用户选定子集时按其选择顺序执行；上表顺序只作建议，不强制。

## 每项完成定义

1. 行为变化有红绿测试（或删除类改动有门禁 / 引用检查兜底）；性能候选记录改前 / 改后测量（命令、环境、数字），无实测不宣称提升。
2. 受影响测试绿：前端 `pnpm --dir adlo/frontend run test:one -- <相关文件>`；Rust 改动 `cargo test -p <crate>`；脚本改动 `node --test <相关文件>`。
3. 类型与格式：`pnpm --dir adlo/frontend run check:review`（静态 + Rust fmt/clippy）；完整 `check:changed` 只在 P4 退出前与 P6 提交前跑。
4. 文档同步：行为 / 契约 / 术语变化更新 `CONTEXT.md`、`GLOSSARY.md`、`docs/architecture/**`、`docs/design-system/**`、ADR（按需，P5 统一表态）。
5. 提交：`type(scope): <summary>`，一项一提交（修复与文档分开）；不绕过 pre-commit、不自动 push。
6. 涉及 UI / 主题 / 浏览器路径时按每项卡片「after 之后，请这样验」走桌面与浏览器模式（真实预览用 `dev:preview`，桌面按需 `dev:tauri` / `ui-probe --attach`）。

## 各候选落地要点

### 01 终端写节奏器：把在途解析字节计入预算

- `TerminalWritePacer` 增加每会话 `inFlightBytes`：`writeToTerminal` 调用时（含 `flushSync`）增加，`onParsed` 回调时减少；写入抛错或返回 false 时兜底扣减 / 回队。
- rAF `flushScheduled` 以 `inFlightBytes` + 待写总量决定是否继续交给 xterm；超限阀改为「待写 + 在途 > MAX_WRITE_QUEUE_BYTES」才触发，且同步阀不得越过 xterm 在途容量。
- 写失败时把 `batch.data` 放回队列头部并重新调度（保留顺序），`onFlush` 仍记录 error；`snapshot()` 暴露 `inFlightBytes`（`terminalPerfCounters` 与 `appPerfMetrics` 同步字段，文档 P5 更新）。
- 测试：fake hooks + deferred `onParsed` 在途场景、超限场景、flushSync 回调、抛错重排；不破坏既有 `terminalXtermPool.test.ts` / `terminalWritePacer` 相关用例。
- 注意事项：`onParsed` 在 xterm 写入抛错时可能不触发（兜底）；pacer 队列变长由后端 WS 256 帧背压兜底；AD §ADR-0052 需在 P5 补口径。

### 02 终端宿主可见性与渲染器归属收进池条目

- 把 `terminalHostVisibility` 的写入方收进 `TerminalXtermPool`（`setHostVisible` 忽略未知 id、`release` 清理、`rekey` 删旧键并转移 / 重置 `webglAddon`），`XtermTerminal` 卸载只调用池接口不再直接写 Map。
- 统一 WebGL 条件为 `isTerminalSessionVisible(sessionId)`（`alternate && hostVisible && !document.hidden`），`XtermTerminal` 的挂载 / visibilitychange / buffer 订阅 / hostVisible prop 走一个 `syncRenderer`。
- rekey 后旧会话的 `webglAddon` / `onGridApplied` / `hostVisibility` 无残留；`enableWebgl` 对已存在 addon 的早退不会让新 key 丢渲染器。
- 测试：`terminalXtermPool.test.ts` release / rekey（未知 id 默认 true、旧键不存在）、`XtermTerminal.resizeGuard.test.tsx` 挂载 / 卸载 / 可见性恢复；更新 `terminal.md` 文件地图（P5）。

### 03 浏览器 WebView 屏外隐藏收成一个 helper

- 新增 `hideTabWebViewOffscreen(hostId, tabId)`（如 `useWebViewVisibility.ts` 导出或新 helper 文件）：从 `useAppStore.getState().browserTabsById` 取 fresh，`isTabInPool` + `shouldHostHideTab(hostId, fresh)` 通过才调用 `window.digitalLife?.browser?.setTabBounds(tabId, OFFSCREEN 1×1)` 并 catch 警告。
- 迁移 `useWebViewLifecycle.ts` 五处隐藏（上一标签、about:blank、卸载清理等）与 `useWebViewVisibility.ts` 的 `hideAllWebViews`；`isTauriShell()` 判定保留在调用侧或 helper 内。
- 测试：`browserHostOwnership.test.ts` 改为直接调生产 helper（含 about:blank / 删除标签 / 迁移两跑序），删掉本地复刻函数；必要时扩 `useWebViewViewHost.test.ts` 锁 lifecycle 调用次数。

### 04 标签 URL 身份键一处，修端口 / hash 漂移

- 在 `browserDisplayUtils.ts` 新增（或统一）tab/meta URL 身份键函数：`protocol + host（含端口，小写、去 www 可选） + path（去尾斜杠） + normalizedQueryForDedup`，去 hash，保留 `modal_id` 语义；`normalizeUrlForDedup` 与 `normalizeMetaUrl` 改由它派生或删除多余变体。
- `applyMetaBroadcast` / `handlePageMeta` 用身份键匹配标签（一次建 index 可选）；`normalizeUrlForCache` 在缓存键场景继续复用（保留 token 剔除口径），不强行合并 `historyDedupKey` / `bookmarkUrlKey`。
- 测试：`useBrowserPageMeta.test.ts` 加「:3000 与 :5173 同 path 不互串」「带 hash 标签仍收标题」；锁行为，删除修复后红。

### 05 浏览器命令按 tab 串行，站点元数据移出标签 FIFO

- `serial_browser_cmd` 改为键控 gate：按 `tab_id` 的 `Arc<tokio::sync::Mutex<()>>`（lazy map）或等价 FIFO 结构，`destroy_tab` / silent destroy 清理；通用 helper 处理 `spawn_blocking` + join error。
- 仅跨 tab 操作（`set_color_scheme_for_all`、`set_agent_intercept`、可能的 `set_zoom` 若全局）走共享全局 gate；`browser_set_agent_intercept` 复用 helper 而非手写锁。
- `browser_site_meta_upsert/remove/clear` 不再走 tab FIFO（由 `PageMetaService.memory` 锁或独立队列保序），与 `get_all` 行为一致。
- 测试：`commands/mod.rs` 扩 `serial_browser_cmd` 系列（同 tab FIFO、跨 tab 并发推进、destroy 清理、全局操作仍有序）；测量计划：并发大 site-meta upsert 下的 `browser_set_tab_bounds` 等待（改前/改后）。

### 06 站点元数据缓存有界策略

- 先 grilling / `domain-modeling`：是否修订 ADR-0021 决定 3；成功缓存条目与失败墓碑分设上限（如成功条目对齐前端 1200 / 16 MiB，墓碑按条数 + 最长保留期限 + 退避仍生效）。
- `PageMetaService` 接受 limits 构造器（生产默认，测试注入小值）；`upsert` / `report` / `note_failure` / `preload` 共享同一淘汰策略，逐出时同步内存与 store；`SiteMetaCacheStore` 增加行数/字节 prune（SQLite 事务内）。
- 把 `preload` / `report` / `note_failure` 的同步 SQLite 调用移出 async worker（`spawn_blocking` 或在调用侧明确 blocking），避免持锁大 IO 占 tokio。
- 测试：新增 limits 单测（淘汰、墓碑、clear/upsert/remove 交错、损坏 / 低配额）、store prune 测试；对照前端 `siteMetaCache.performance.test.ts` 口径；测量计划：N URL 合成写入后 DB 行数 / 字节 / get_all payload / working set 改前→改后。

### 07 存储 DTO 与策略壳 / 服务端共用一份

- 在 `adl-kernel::storage` 或共享模块收 DTO（`StorageStatus` / `StoragePathPatch` / `StorageCategoryStatus` / `StorageReport*` / `Preflight*` 等 camelCase 形状）与 `patch_to_selection`、`category_statuses`、`report_dto`、preflight 装配；平台差异（defaults、可选 disk-space probe 闭包）参数化。
- `commands/storage.rs` 与 `handlers/storage.rs` 只保留 adapter（取 AppState / ServerState、调用共享函数、序列化测试）；不引入 `adl-browser DownloadManager` 到 kernel。
- 迁移现有 pure 单测到共享 module，两端各留薄序列化 / parity 测试；保持 `free_bytes` / 空间错误只在桌面合成。

### 08 CDP 客户端收一份

- 新增 `adlo/scripts/lib/cdp-client.mjs`：`connect(wsUrl, { requestTimeout, WebSocketImpl? })` 提供 `send`（每请求超时 + 关闭/错误 failAll + 清理 timer）、`evaluate(client, expr)`（共享异常格式化，沿用 ui-probe `formatEvaluationError` 语义）、可选 `hoverElement` / 拖拽辅助；`ui-probe.mjs` 与 `cdp-eval.mjs` import 它并删除本地实现。
- 保留 ui-probe `--attach` / `--url` 输出与 cdp-eval `--file` / `--expr` 行为；hover 前滚动 + 100ms 等待统一。
- 测试：新增 `cdp-client.test.mjs` 注入 fake WebSocket，断言 timeout 拒绝、close/error 拒绝全部 pending；既有 `ui-probe.test.mjs` / `cdp-target.test.mjs` 保持绿。

### 09 门禁测试计划与 tests 缓存共用 changed-set

- `git-scope.mjs` 的 `changedFiles` 增加 opt-in 详细输出（如 `{ detailed: true }` 返回 name-status map 或合并函数），默认 ACMR 行为不变；`computeCodeDigest` 消费该详细输出（含 untracked / D / R / C）并删除私有 `git` 调用 + `parseNameStatus` 中的重复逻辑（若可由共享解析）。
- `isTestIrrelevantPath` 基于 `isDocsPath` + Markdown/prototype 规则，避免两套 docs 口径。
- 修复 CSS 样式锁发现：用 `${prefix}src/**/*.css.test.ts`（或 repo 相对正确路径）传给 `git`，并把发现逻辑抽成可测纯函数（输入 ls-files 输出 + prefix）；测试锁住 `StartupOverlay.css.test.ts` 能被列出。
- 测试：`check-changed-tests-cache.test.mjs` 断言 git 调用次数（或不再直接调用 git）与 D/R 夹具；`git-scope.test.mjs` 临时仓库 D/R；CSS 锁发现单测；`check-gate-composition.test.mjs` 相关 wiring 保持；P5 更新 `quality-gates.md` 说明。

### 10 阻塞类命令与处理统一 offload

- 壳层与服务端各收一个 blocking offload helper（泛型 `offload(f)` / `run_blocking`），统一 join error → `AppError::Internal` / `CommandError` 映射；替换重复包装（storage.rs / download_commands.rs / app.rs 等）。
- 转 async + offload：`download_update_settings`（整个 `update_settings` 在一个 closure 内，保持 settings mutex 原子性）、`download_resolve_conflict_path`（Path::exists 循环）、`download_open_default_folder` / `download_open_file` / `download_show_in_folder`（核对 OS 调用可 off-thread，与 default_browser 先例一致）、`storage_cancel_pending`（locator 读/写/rename）。
- 可选同轮或后续：`refresh_managed_bins` / `detect_system_bin` 的同步 IO 与子进程迁到 offload（范围更大，用户确认后做）。
- 测试：现有 download_manager 单测 + offload helper 单测 + 命令 wrapper 错误映射；测量计划：持下载 DB 写锁 / 慢路径时调用同步命令的 UI 响应对比。

### 11 可见性轮询 primitive

- 新增 `useVisibilityPolling({ active, intervalMs, tick, immediate = true })`（放 `app/hooks/`）：仅 `active && !document.hidden` 时启动首次 tick + interval；`visibilitychange` 可见恢复立即 tick 并重建；hidden / `active=false` / unmount 清理；`intervalMs` 变化重建；`tick` 用最新 ref 避免重复重建。
- 迁移 `ClipboardHistoryList.tsx`（`tick = () => fetchClipboardHistory(true)`；首次挂载可保留 `fetchClipboardHistory()` 语义但受 visible 门控）与 `SystemMonitorPanel.tsx`（间隔随折叠态 1s/2s）；逐项核对 `BrowserDefaultSettings` / `useDshSettings` / `appPerfMetrics` 是否同口径（后两者可保留但注明）。
- 测试：复制 `SystemMonitorPanel.performance.test.tsx` 的 fake timers 样式到 `ClipboardHistoryList.test.tsx`（hidden=true 挂载推进 20s 0 次；visible 后立即 + 周期；折叠 active=false 0 次）；删 hidden 守卫后用例红。

### 12 WebView 生命周期 effect 依赖 primitive

- `useWebViewLifecycle.ts` 生命周期 effect 依赖收窄为 `activeTab?.id` / `activeTab?.url`（或明确 primitive 组合），内部通过 `browserTabsById` / ref 读取最新对象；同 id + url 重跑时提前返回（保留 overlay / reveal pending 分支语义）。
- 删除未读取的 `tabUrlMapRef`（或接回同 tab URL 导航用途，需 grilling 定）；确保 URL 变化仍触发重新激活 / 边界同步。
- 测试：`useBrowserViewHost.test.ts` 加 rerender `{...tab, title:'x'}` 后 `browser.activateTab` / `setTabBounds` 调用不增加；URL 变化、overlay 放置、reveal pending 既有用例保持绿。
