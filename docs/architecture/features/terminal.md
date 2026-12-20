# 终端（Terminal）

> 术语以 [GLOSSARY.md](../../../GLOSSARY.md) 的「终端」分组为准：终端标签承载多个终端窗口，每个窗口对应一个终端会话（PTY shell）。
> 本文只做当前实现的文件地图与生命周期索引，历史设计见 `docs/superpowers/specs/2026-10-07-terminal-multipane-design.md`。

## 文件地图

| 层 | 文件 | 职责 |
| --- | --- | --- |
| 运行时单例 | `frontend/src/app/features/terminal/terminalPtyRuntime.ts` | PTY 创建/输出订阅/kill/激活；kill→重建的 rekey 与输出缓冲 |
| 会话账本 | `frontend/src/app/features/terminal/terminalSessionRegistry.ts` | created / live / retired 身份与 dims；teardown 策略的唯一账本 |
| xterm 池 | `frontend/src/app/features/terminal/terminalXtermPool.ts` | 按 sessionId 持有 xterm；离屏测量、rekey、网格提交、fit/主题/字号、按缓冲区切换渲染器、条目级宿主可见性 `hostVisible` 与 `setHostVisible`/`getHostVisible` |
| 输出节奏 | `frontend/src/app/features/terminal/terminalWritePacer.ts`、`terminalOutputPacing.ts` | 写入合批与首屏补写、待写 + 在途字节账本、rAF 预算、可见性策略与解析预算 |
| 宿主可见性 | `terminalXtermPool.ts` 的 `PooledXterm.hostVisible`（`terminalOutputPacing.ts` 叠加窗口级条件） | 渲染侧经池 `setHostVisible` 登记「面板当前可见」（未知 id 直接返回，不保留状态）；写入预算消费显式输入，不探测祖先 DOM |
| 终端时钟 | `frontend/src/app/features/terminal/terminalTiming.ts` | resize 稳定、渲染器 refit、PTY 就绪轮询与帧调度常量 |
| 网格提交 | `frontend/src/app/features/terminal/terminalGridCommitter.ts` | 待提交尺寸合并、解析队列排队、resize/refresh 与 PTY 上报 |
| 尺寸控制 | `frontend/src/app/features/terminal/terminalResizeController.ts` | rAF 合并尺寸请求；shell 与 TUI 拖拽期冻结、停止变化后一次提交 |
| 视图 Hook | `frontend/src/app/features/terminal/useTerminalPtyLifecycle.ts`、`useTerminalPaneController.ts` | 启动单例、活动标签激活 effect、转发输入/缩放/kill；面板与中心共用的窗格动作组合 |
| 窗格组件 | `components/terminal/TerminalPaneView.tsx` | 单窗口：xterm + 右上角动作 + 错误提示 |
| 网格/布局 | `components/terminal/TerminalPaneGrid.tsx`、`features/terminal/useTerminalPaneLayout.ts`、`terminalPaneLayout.ts` | 均分/自由布局、边界拖拽、按标签持久化 |
| 布局卡片 | `components/terminal/TerminalLayoutCard.tsx` | 自定义布局：排序、交换、标注 |
| 工具栏/菜单 | `features/terminal/TerminalPanel.tsx`（右侧）、`features/center/CenterTerminalView.tsx`（中心）、`TerminalShellSelector.tsx`、`useTerminalMenus.ts` | 布局模式、增加终端、Shell/工作区绑定、更多操作 |
| 状态 | `stores/slices/terminalSlice.ts`、`terminalSliceTypes.ts` | 标签/窗口/会话身份与持久化字段 |
| 侧栏标签树 | `features/workspace-terminal/useTerminalTabDnd.ts`、`terminalTabDnd.ts`、`terminalWorkspaceIds.ts` | 标签行插入/工作区放入、跨工作区移动与顺序持久化 |
| 后端 PTY | `crates/pty/src/*`、`crates/server/src/pty_ws.rs` | 壳层解析、ConPTY 会话、WS 输出通道 |
| ConPTY 宿主 | `crates/rust-pty`（vendored 补丁）、`src-tauri/resources/conpty/<arch>/` | 外挂 OpenConsole 透传；加载失败回退 in-box（见下节） |
| 测试 | `features/terminal/__tests__/`、`components/terminal/__tests__/` | 运行时、池、布局、工具栏、动作按钮 |

## 生命周期

1. 新建标签/窗口 → `activatePane` 收口所有激活。
2. `attachSession` 等待容器可测 → `measureDimensions` 得到出生尺寸 → `pty.create`。
3. 成功后写 store `sessionId`（运行时会话账本）→ `XtermTerminal` 挂载时 `acquire` 池条目；池条目建立前的输出由 `TerminalWritePacer` 的首屏缓冲暂存。
4. kill 只清 PTY 与运行时账本、保留 xterm 池；重新激活时 `rekey` 复用实例并写 RIS（`\x1bc`）清屏。
5. 关闭窗口/标签时 `release` 池条目并丢弃缓冲；替换失败、创建期间窗口被关或抛异常同样释放。

## 尺寸策略

窗口/面板尺寸变化由 `TerminalResizeController` 统一调度，shell 与 TUI 使用同一冻结策略：

- **拖拽期冻结**：连续变化期间不改 xterm 网格、不通知 PTY；尺寸安静 `TERMINAL_RESIZE_SETTLE_MS`（120ms）后提交一次。长行折行点不再逐帧变化，提示符不会左右抖动；代价是拖拽中内容不跟随宽度，松手/停顿后一次落位。
- **网格提交与上报**：网格变更收敛到唯一入口 `terminalXtermPool.applyGrid(sessionId, cols, rows)` → `TerminalGridCommitter.apply`。xterm 的 `write()` 是**异步解析**（`WriteBuffer` 分片），`resize()` 是同步的——直接 resize 会让旧几何帧落进新网格（实测 80 列帧 + 立刻改到 40 列 → 24 个残留字符）。因此提交前先让 `TerminalWritePacer.flushSync` 落地待写输出，再用一次空写入把「提交网格」排到解析队列末尾；解析排空后才 `resize`（WebGL 期间隐藏一帧）+ `refresh`，随后**立即**回调 `onGridApplied` 上报 PTY。不做上报去抖：拖拽期网格已冻结，延迟会留下「emulator 已变宽、shell 仍旧宽度」的窗口。同会话的中间尺寸合并，只提交最后一帧；`setFontSize`、重新挂载、首次 fit 走 `requestFit`，不直接 `fit()`。
- **渲染器**：shell 用 DOM 渲染器（无 WebGL resize 黑帧）；TUI（备用屏幕）用 WebGL 渲染器 + 冻结提交（避开 resize 清空画布）。`terminalXtermPool` 在进入备用屏幕时加载 WebglAddon、回到 shell 时 dispose；`XtermTerminal` 订阅 `buffer.onBufferChange`，挂载时也按 `buffer.active.type` 同步一次，切换后补一次 fit 收敛两种渲染器的字符度量差异。
- **光标行 reflow**：实时实例打开 `reflowCursorLine`；`features/terminal/xtermCursorReflow.ts` 在 `Buffer.resize` 外层记录光标在逻辑行内的单元格偏移，resize 后按新列宽放回同一偏移（覆盖 xterm `#6130` / `#5295`）。安装前校验 `resize/x/y/ybase/_cols/lines.get`，缺失时静默跳过；RIS/rekey 重建 Buffer 后必须重装。排查内部行为先读 `node_modules/@xterm/xterm/src/common/buffer/Buffer.ts` 与 `BufferReflow.ts`（随包带 TS 源码），再对照上游 issue，不要读压缩后的 bundle。
- **最小化/隐藏/视口坍缩**：`hostVisible` 由渲染侧显式传入（右面板 `activeRightTool` / `collapsed`），`document.hidden` 在策略层叠加；`shouldFitTerminal` 跳过测量（`document.hidden`、视口坍缩到 ≤320×240（最小化实测 144×19，容器被 CSS 最小尺寸托到约 200×120，直接 fit 得到 23×6 网格）或容器零尺寸；不依赖窗口焦点），恢复可见后由 ResizeObserver / `visibilitychange` / 窗口 `resize` 重新收敛。
- **PSReadLine 限制**：放宽已折行的提示符后，PSReadLine 缓存的 `_initialX` 仍可能把输入写到旧列；终端侧无法恢复（上游 `#3637`，Windows Terminal/VS Code 同样复现）。边界与临时规避见 [psreadline-resize-anchor-2026-12-13.md](../../knowledge-base/interaction/terminal/psreadline-resize-anchor-2026-12-13.md)。

## 输出链路（Windows ConPTY）

PTY 由 `adl-pty` 经 rust-pty 创建。宿主实现有两套，按可用性选择：

- **外挂 OpenConsole（首选）**：`adl-pty` 的 `ensure_conpty_library()` 在首次建会话前
  从 `<exe_dir>/resources/conpty/<arch>/conpty.dll` 加载 Microsoft 的 `conpty.dll`
  （`<arch>` = `x64`/`arm64`/`x86`，当前随包只有 `x64`），同目录必须有
  `OpenConsole.exe`（`conpty.dll` 从自身目录启动它）。这一宿主把子进程的 VT 输出
  **逐字节透传**，不做 conhost 差分重绘——TUI 的残影类问题在这一层消失。
- **in-box conhost（回退）**：DLL 缺失/加载失败时 `warn` 并继续用 kernel32 的实现；
  终端仍可用，但会重新出现「重绘 vs TUI 自绘」的残影。

约束：

- 创建/关闭/调整三个函数必须**同源**（外挂 `HPCON` 不能交给 in-box 释放或 resize）；
  vendored `rust-pty` 在进程内只解析一次并在三处共用。
- `dwFlags` 固定 0：该版 OpenConsole 默认即 passthrough；历史 `0x8`
  （`PSEUDOCONSOLE_PASSTHROUGH_MODE`）已改名 `GLYPH_WIDTH_GRAPHEMES`，不要按老资料传。
- 资源随 `bundle.resources` 分发（dev 构建由 tauri-build 复制到
  `target/<profile>/resources/`）；资产来源与校验值见
  `src-tauri/resources/conpty/VENDORED.md`，补丁见 `crates/rust-pty/VENDORED.md`，
  源码锁见 `crates/pty/tests/conpty_passthrough.rs`。
- 取证与坑：[conpty-openconsole-passthrough-2026-12-11.md](../../knowledge-base/interaction/terminal/conpty-openconsole-passthrough-2026-12-11.md)。

### 输出合批与背压

透传模式下 1 行输出 ≈ 1 次很小的读取（实测 `cmd type` 平均 161 B/帧、7358 帧/秒），
逐块直接成帧会把帧数和 JSON 开销放大一到两个数量级，并占满 WebView 主线程。链路约定：

| 层 | 行为 | 位置 |
| --- | --- | --- |
| PTY 读取 | 按 32 KiB / 8 ms 攒批（硬上限 256 KiB），EOF 前先发尾批再发 `terminated` | `crates/pty/src/coalesce.rs`、`session_manager.rs` |
| WS 出站 | **有界**队列（256 帧）；队满时 `emit_output` 等待 → 背压传导到 PTY 读取；发送任务整批 `feed` + 一次 `flush` | `crates/server/src/pty_ws.rs` |
| 前端落地 | 每会话按可见性给预算：可见 256 KiB/帧、不可见 8 KiB/帧（积压 ≥2 MiB 回落可见预算）；交出的批次同时受「待写 + 在途 ≤4 MiB」头寸限制，预算外的字节留到下一帧 | `terminalWritePacer.flushScheduled` |
| 内存护栏 | 每会话待写 + 已交给 xterm 尚未解析完成的在途字节合计按 4 MiB 预算约束；触及内存阀时只按剩余头寸有界同步溢出（不整段倾倒），头寸耗尽时仅入队并首次记录停发遥测，等解析回调释放；写入抛错批次回队首并恢复调度 | `terminalWritePacer` + `terminalOutputPacing.MAX_WRITE_QUEUE_BYTES` |

实测（真实 PTY + WS，2.39 MB 输出）：合批前 14811 帧 / 7358 帧/秒 / 线上 2.39 MB，
合批后 75 帧 / 46.9 帧/秒 / 线上 1.18 MB。

## 布局持久化

- `terminalPaneLayoutStore` 按标签 id 保存 `mode`（equal/free）、列/行比例与自由模式矩形。
- `resetAuto` / 「恢复自动布局」回到 `defaultPaneLayout`（equal + 等分）。
- 自定义布局卡片只在 equal 模式提供，排序/标注同样按标签持久化。
- 右侧终端侧栏的终端标签支持指针拖拽：标签行上下半区为目标标签前/后插入（可跨工作区并写回目标 workspaceId），拖到工作区头/空白区为放入该工作区末尾；`sortOrder` 与 `workspaceId` 写回持久化标签数组。经中心显示再返回右侧面板只改 `location`，不改所属工作区。拖拽抬起副本保留图标与名称、省略悬停操作按钮。

## 调试入口

- dev 模式在 DevTools Performance 面板看 `adl:terminal:*` 标记（attach/pty-return/first-output）。
- 性能采样（默认关闭；正式发布构建在编译期关闭自动遥测能力；仅本地测试构建 / dev 在显式请求 `ADL_PERF_TELEMETRY=1` 或 `--perf-telemetry` 时每 10s 自动采样并写滚动 JSONL：`perf-logs-*.jsonl`，2h 时间窗 / 最近 12 文件 / 16MiB 分片；release 在 `<数据根>/logs/`，debug 在仓库根 `.adl-logs/`，浏览器预览在 `<app dir>/.adl-logs/`；旧版遗留 `perf-logs` 不自动删除）：字段与排查流程见 [auto-perf-telemetry-handoff.md](../../performance/auto-perf-telemetry-handoff.md)；手动入口在所有构建可用：`window.__adlPerf` 的 `snapshot()` / `start(ms)` / `stop()` / `samples()` / `reset()`（`stop()` 释放采样/lag 定时器与长任务观察器）。
  采样内容为 JS 堆、DOM 节点数、长任务累计与窗口增量、事件循环滞后（最近/窗口最大）、终端帧/字节/落地速率摘要，以及每会话的输出帧/字节/落地耗时/积压/可见性。
  发布版调试端口开启方式（仅手动 `window.__adlPerf` 取证需要）：`ADL_WEBVIEW_DEBUG_ALLOW_RELEASE=1` + `ADL_WEBVIEW_DEBUG_PORT=<port>` 重启，
  再用 `node adlo/scripts/cdp-eval.mjs --port <port> --file <脚本>` 读取（见
  [session-evidence.md](../../agents/session-evidence.md)）。
- 尺寸/渲染器相关日志统一前缀 `[adl-terminal]`（`console.debug`）：`resize.measure`（提交后的列/行与容器宽高）、`renderer.webgl-enabled` / `renderer.webgl-disabled` / `renderer.webgl-fallback` / `renderer.webgl-context-lost`。
- 终端日志按进程落 `.adl-logs/`；前端调试日志写入同名目录（界面不再提供复制按钮，Agent / 控制台通过 `window.__exportDebugLogs` 读取）。
- 「终端空白 / 画不出东西」先分清数据层与绘制层：`ADL_WEBVIEW_DEBUG_PORT=<port> pnpm dev:tauri`（dev 构建才认该变量）挂 CDP，用
  `Runtime.evaluate` 里 `import('/src/app/features/terminal/terminalXtermPool.ts')` 拿页面同一模块实例读 `pool` 内 `Terminal.buffer`，
  再用 `Page.captureScreenshot` 看合成后的像素。判据与坑见
  [terminal-canvas-overlay-cover-2026-12-01.md](../../knowledge-base/interaction/terminal/terminal-canvas-overlay-cover-2026-12-01.md)。
