# 终端（Terminal）

> 术语以 [GLOSSARY.md](../../../GLOSSARY.md) 的「终端」分组为准：终端标签承载多个终端窗口，每个窗口对应一个终端会话（PTY shell）。
> 本文只做当前实现的文件地图与生命周期索引，历史设计见 `docs/superpowers/specs/2026-10-07-terminal-multipane-design.md`。

## 文件地图

| 层 | 文件 | 职责 |
| --- | --- | --- |
| 运行时单例 | `frontend/src/app/features/terminal/terminalPtyRuntime.ts` | PTY 创建/输出订阅/kill/激活；kill→重建的 rekey 与输出缓冲 |
| xterm 池 | `frontend/src/app/features/terminal/terminalXtermPool.ts` | 按 sessionId 持有 xterm；离屏测量、rekey、待补写输出、fit/主题/字号、按缓冲区切换渲染器 |
| 尺寸控制 | `frontend/src/app/features/terminal/terminalResizeController.ts` | rAF 合并尺寸请求；shell 限频提交、TUI 冻结后一次提交 |
| 视图 Hook | `frontend/src/app/features/terminal/useTerminalPtyLifecycle.ts` | 启动单例、活动标签激活 effect、转发输入/缩放/kill |
| 窗格组件 | `components/terminal/TerminalPaneView.tsx` | 单窗口：xterm + 右上角动作 + 错误提示 |
| 网格/布局 | `components/terminal/TerminalPaneGrid.tsx`、`features/terminal/useTerminalPaneLayout.ts`、`terminalPaneLayout.ts` | 均分/自由布局、边界拖拽、按标签持久化 |
| 布局卡片 | `components/terminal/TerminalLayoutCard.tsx` | 自定义布局：排序、交换、标注 |
| 工具栏/菜单 | `features/terminal/TerminalPanel.tsx`（右侧）、`features/center/CenterTerminalView.tsx`（中心）、`TerminalShellSelector.tsx`、`useTerminalMenus.ts` | 布局模式、增加终端、Shell/工作区绑定、更多操作 |
| 状态 | `stores/slices/terminalSlice.ts`、`terminalSliceTypes.ts` | 标签/窗口/会话身份与持久化字段 |
| 后端 PTY | `crates/pty/src/*`、`crates/server/src/pty_ws.rs` | 壳层解析、ConPTY 会话、WS 输出通道 |
| ConPTY 宿主 | `crates/rust-pty`（vendored 补丁）、`src-tauri/resources/conpty/<arch>/` | 外挂 OpenConsole 透传；加载失败回退 in-box（见下节） |
| 测试 | `features/terminal/__tests__/`、`components/terminal/__tests__/` | 运行时、池、布局、工具栏、动作按钮 |

## 生命周期

1. 新建标签/窗口 → `activatePane` 收口所有激活。
2. `attachSession` 等待容器可测 → `measureDimensions` 得到出生尺寸 → `pty.create`。
3. 成功后写 store `sessionId` → `XtermTerminal` 挂载时 `acquire` 池条目；池条目建立前的输出由 `pendingOutput` 缓冲。
4. kill 只清 PTY 与运行时账本、保留 xterm 池；重新激活时 `rekey` 复用实例并写 RIS（`\x1bc`）清屏。
5. 关闭窗口/标签时 `release` 池条目并丢弃缓冲；替换失败、创建期间窗口被关或抛异常同样释放。

## 尺寸策略

窗口/面板尺寸变化由 `TerminalResizeController` 统一调度，按缓冲区类型分两条路径：

- **普通 shell**：DOM 渲染器；rAF 合并请求后按 60ms 间隔提交 `terminal.resize()` 并同步上报 PTY，尾帧补一次。内容持续跟随窗口，同时避免逐帧换行点反复变化造成的左右抖动。
- **TUI（备用屏幕）**：WebGL 渲染器；拖动期间冻结（不改网格、不通知 PTY），尺寸停止变化 100ms 后一次提交并全量重绘。提交时先 `visibility: hidden`、下一帧再恢复，消除 WebGL 画布 resize 的「瞬间假变大」。离开 TUI 后残留的冻结目标直接丢弃，由 shell 分支按新渲染器重新测量。
- **渲染器切换**：`terminalXtermPool` 在进入备用屏幕时加载 WebglAddon、回到 shell 时 dispose；`XtermTerminal` 订阅 `terminal.buffer.onBufferChange`，挂载时也按 `buffer.active.type` 同步一次（池条目在标签切换期间存活），切换后补一次 fit 收敛两种渲染器的字符宽度差异。
- 最小化/面板隐藏/窗口失焦时跳过测量（`shouldFitTerminal`），恢复可见后由 ResizeObserver / `visibilitychange` / `focus` 重新收敛。
- **写入与 resize 的顺序**：xterm 的 `write()` 是**异步解析**（`WriteBuffer` 分片），`resize()` 是同步的——先把字节从我们的 rAF 队列 flush 进 xterm 队列并不够，解析仍可能发生在 resize 之后，旧几何帧会被按新网格解析（实测 80 列帧 + 立刻改到 40 列 → 24 个残留字符）。因此池内把网格变更收敛到唯一入口 `terminalXtermPool.applyGrid(sessionId, cols, rows)`：先调私有 `flushWriteBufferSync` 落地待写输出，再用一次空写入把「提交网格」排到解析队列末尾；解析排空后才 `resize`（WebGL 期间沿用隐藏一帧）+ `refresh`，最后回调 `onGridApplied` 由挂载侧上报 PTY（先上报会让应用在旧网格上重绘）。同会话的中间尺寸合并，只提交最后一帧；`setFontSize`、重新挂载、首次 fit 一律走 `requestFit`，不再直接 `fit()`。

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

## 布局持久化

- `terminalPaneLayoutStore` 按标签 id 保存 `mode`（equal/free）、列/行比例与自由模式矩形。
- `resetAuto` / 「恢复自动布局」回到 `defaultPaneLayout`（equal + 等分）。
- 自定义布局卡片只在 equal 模式提供，排序/标注同样按标签持久化。

## 调试入口

- dev 模式在 DevTools Performance 面板看 `adl:terminal:*` 标记（attach/pty-return/first-output）。
- 尺寸/渲染器相关日志统一前缀 `[adl-terminal]`（`console.debug`）：`resize.measure`（提交后的列/行与容器宽高）、`renderer.webgl-enabled` / `renderer.webgl-disabled` / `renderer.webgl-fallback` / `renderer.webgl-context-lost`。
- 终端日志按进程落 `.adl-logs/`；前端调试日志写入同名目录（界面不再提供复制按钮，Agent / 控制台通过 `window.__exportDebugLogs` 读取）。
- 「终端空白 / 画不出东西」先分清数据层与绘制层：`ADL_WEBVIEW_DEBUG_PORT=<port> pnpm dev:tauri`（dev 构建才认该变量）挂 CDP，用
  `Runtime.evaluate` 里 `import('/src/app/features/terminal/terminalXtermPool.ts')` 拿页面同一模块实例读 `pool` 内 `Terminal.buffer`，
  再用 `Page.captureScreenshot` 看合成后的像素。判据与坑见
  [terminal-canvas-overlay-cover-2026-12-01.md](../../knowledge-base/interaction/terminal/terminal-canvas-overlay-cover-2026-12-01.md)。
