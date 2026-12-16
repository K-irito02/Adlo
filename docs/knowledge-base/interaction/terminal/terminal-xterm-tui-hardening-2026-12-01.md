# 终端 xterm.js TUI 显示异常候选加固与观测（2026-12-01）

> 状态：**已定位并分两轮修复**（2026-12-02 尺寸策略定稿；2026-12-11 确认 resize 竞态修复不完整，改为「解析排空后提交网格」；同轮另见 in-box conhost 重绘的 ConPTY 修复）。历史「候选加固」记录保留在下方。

## 用户报告症状（未复现证实）

1. TUI 绘制不平滑，边缘/描边有锯齿、凹凸。
2. 终端窗口大小变化后 TUI 错位/混乱/显示异常。
3. 终端标签/面板切换或隐藏后再显示，TUI 错位/样式乱/显示异常。
4. 偶发卡顿/冻结，鼠标点击和输入不起作用。
5. 对照：用户在 Windows 系统终端中使用同一 OpenCode TUI 无上述问题。

## 候选加固

| 方向 | 改动 | 代码 |
| --- | --- | --- |
| WebGL 优先渲染 | acquire 时尝试 `@xterm/addon-webgl`；`onContextLoss` 自动 dispose 并回退 canvas；记录 renderer 事件 | `adlo/frontend/src/app/features/terminal/terminalXtermPool.ts` |
| reattach/resize 刷新 | 可见恢复时 `fit -> proposeDimensions -> applySessionSize -> refresh`；resize fit 后 `refresh(0, rows-1)`；不可见不误 fit | `terminalXtermPool.ts`、`terminalPtyRuntime.ts`、`XtermTerminal.tsx` |
| PTY 输出合并写入 | pooled xterm 写入改为 rAF 合并 flush（test env 直写兼容）；rekey 前同步 flush 待写 buffer；writeBuffers 加 256KB cap | `terminalXtermPool.ts`、`terminalPtyRuntime.ts` |

## 观测日志

统一前缀 `[adl-terminal]`（`console.debug`，受 debugLogCollector 捕获，测试环境不输出）：

- `renderer.webgl-enabled` / `renderer.webgl-fallback` / `renderer.webgl-context-lost`
- `acquire.create` / `acquire.initial-fit` / `reattach.fit` / `reattach.skip-fit` / `reattach.fit-error`
- `resize.fit` / `resize.skip-fit` / `activate.fit-request` / `activate.fit-error`
- `pty.resize`
- `output.chunk` / `output.flush` / `output.flush-cap` / `output.flush-sync-error` / `pending.drop-overflow`

## 验证

- 定向 vitest：`terminalXtermPool.test.ts`、`terminalPtyRuntimeSingleton.test.ts`、`XtermTerminal.resizeGuard.test.tsx`（33 tests passed）。
- `pnpm --dir frontend typecheck` 通过。
- `check:changed` 通过（含 vitest 597 files / 5713 passed）。
- GUI 复现验证待用户补充；若复现，请提供 `[adl-terminal]` 日志与截图/录屏。

## 已知低风险记录

- WebGL `onContextLoss` 捕获创建时 sessionId；rekey 后 renderer 诊断字段可能不更新，不影响终端功能。
- 单个超 256KB chunk 在空 writeBuffer 时仍入队等待 rAF；多 chunk 累积受 cap 约束。

## 修订（2026-12-02）：尺寸策略定稿与渲染器分工

resize 问题的根因已定位并修复（不再是「候选加固」）：原实现用 120ms 尾去抖把本地 fit 与 PTY 上报串行化，连续拖动期间不执行，停止后才补一帧。最终策略：

| 缓冲区 | 渲染器 | 尺寸提交 | 说明 |
| --- | --- | --- | --- |
| 普通 shell | DOM | rAF 合并 + 60ms 限频提交并同步 PTY，尾帧补一次 | 逐帧重排会让长行换行点每帧变化，叠加指针微小来回移动表现为左右抖动 |
| TUI（备用屏幕） | WebGL | 拖动期间冻结，停止 100ms 后一次提交 + 全量重绘 | 逐帧 resize 会清空画布产生黑屏，且 SIGWINCH 会触发整屏重绘 |

- 渲染器按 `terminal.buffer.onBufferChange` 切换：进入备用屏幕加载 WebglAddon，回到 shell dispose；`XtermTerminal` 挂载时也按当前缓冲区同步一次（池条目在标签切换期间存活）。两种渲染器字符宽度不同，切换后补一次 fit。
- TUI 提交前临时 `visibility: hidden`、下一帧恢复，消除 WebGL 画布 resize 的「瞬间假变大」。
- 最小化/视口坍缩/面板隐藏时不测量；恢复可见由 ResizeObserver / `visibilitychange` / 窗口 `resize` 重新收敛（2026-12-16 更新：移除窗口焦点门控，见文末）。

`[adl-terminal]` 日志键（尺寸相关）：`resize.measure`、`renderer.webgl-enabled` / `renderer.webgl-disabled` / `renderer.webgl-fallback` / `renderer.webgl-context-lost`。

## 修订（2026-12-10）：根因确认——resize 前未落地 rAF 合批输出

上面「候选加固」阶段的错位现象在本轮被定位到真正根因（用户在正式版稳定复现、dev 版复现不出，指向生产构建时序）：

- `terminalXtermPool.enqueueWrite` 把 PTY 输出按 `requestAnimationFrame` 合批后再 `terminal.write`；
- `TerminalResizeController.apply` 是**同步** `terminal.resize()`，可能插到「旧几何那一帧已到达、但还没 flush」之间；
- 旧几何帧于是被写进刚改尺寸的新网格，产生 TUI 自己模型之外的残留单元格。TUI 平时按差分重绘、只在 SIGWINCH 时整屏重绘，所以这些残留要等到下一次整屏重绘（例如再改一次尺寸）才被覆盖，期间表现为重影 / 错行 / 多层叠加；`refresh` 与滚动都无效，重启 TUI 同样能恢复。

修法：`terminalXtermPool.flushPendingWrites(sessionId)`（包装既有 `flushWriteBufferSync`），`XtermTerminal.apply` 在 `terminal.resize()` 之前调用——与 `rekey` 前先 flush 的既有约束同一条。（2026-12-11 修订：该修复不完整，包装已删除；网格变更统一走 `applyGrid`，flush 现为私有 `flushWriteBufferSync`，见下节。）

取证与证伪记录（dev 实例 + CDP，真实 opencode TUI）：

- 子进程控制台尺寸与 xterm 网格一致（`115x47` / `87x47`），排除「PTY 与网格失配」；
- 只改行数（47→51→47）或列数（87↔115）后，缓冲区与截图完全一致（`bufferDiffRows=0` / `samePixels=true`），排除「单纯 resize 必然错乱」；
- 修复后用户在本地产出的 release 构建上按原始触发序列实测不再复现。

## 修订（2026-12-11）：上一版修复不完整——resize 必须等 xterm 解析排空

2026-12-02 的「resize 前先 flush」修复被证伪：`f9319525f` 已包含在 v0.1.3（`git merge-base --is-ancestor f9319525f v0.1.3` 返回 0），用户仍能复现。原因是 flush 只把字节从我们的 rAF 队列搬进 xterm 的解析队列，**解析仍发生在 resize 之后**。

合成帧实测（真实 xterm 6.0.0，alternate 屏幕；80 列 × 24 行、每行右端写 `Z`，随后改到 40 列）：

| 路径 | `Z` 残留数 | `Z` 所在列 | 正常 `a` 行数 |
| --- | --- | --- | --- |
| 旧：`write(frame)` 后立刻 `resize(40)` | 24 | 39 | 0 |
| 新：`pool.applyGrid(40, 24)` | 0 | — | 24 |

旧路径整帧被按新几何解析，`CUP(r;80)` 被钳到第 39 列，24 个 `Z` 全部落成残留字符。

修法：网格变更收敛到唯一入口 `terminalXtermPool.applyGrid(sessionId, cols, rows)`——先 flush 待写输出，再用一次空写入把「提交网格」排到解析队列末尾；解析排空后 `resize` + `refresh`，最后 `onGridApplied` 通知挂载侧上报 PTY（先上报会让应用在旧网格上重绘）。同会话中间尺寸合并，只提交最后一帧；`setFontSize` / 重新挂载 / 首次 fit 走 `requestFit`；`activatePane` 不再「先 fit 后上报」。

同一轮还确认了**另一类残影**（无 resize 也出现、Windows Terminal 干净）来自 in-box conhost 对 VT 输出的重绘，与 resize 竞态相互独立，见 [conpty-openconsole-passthrough-2026-12-11.md](./conpty-openconsole-passthrough-2026-12-11.md)。

## 修订（2026-12-16）：fit 门控不依赖窗口焦点

在 Tauri/WebView2 中，顶层窗口焦点与 WebView2 子窗口焦点并不一致：实测原生 `window.isFocused()` 在 WebView 持有焦点时返回 `false`；拖拽标题栏或系统最大化时，WebView DOM 的 `focus` / `blur` 也可能抖动或缺失成对事件。把窗口焦点作为终端 fit 门控，会让 ResizeObserver 触发的尺寸收敛被永久跳过（尤其右侧面板展开 → 运行 OpenCode TUI → 收起面板，或小窗打开 TUI → 最大化，画布停在旧宽度）。

现行 `terminalFitGuard.shouldFitTerminal` 只检查：`!document.hidden`、视口未坍缩（宽/高均大于 320×240；正常应用最小窗口 640×480；实测 WebView2 最小化视口为 144×19，而 CSS 最小尺寸把终端容器托到约 200×120，直接 fit 会得到 23×6 极小网格）、容器宽高均大于 0。恢复路径由 ResizeObserver、`visibilitychange` 与窗口 `resize` 触发，不再监听 `focus` / `blur`。
