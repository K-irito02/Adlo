# libghostty-vt 终端性能基线（工单 11）

> 范围：新终端架构（Rust `adl-server` 引擎 + 前端 `TerminalView` 自建渲染器）下复测 OpenCode TUI 时代理命令负载相关的终端链路指标与性能回归入口。

## 1. 根因与修复回顾

工单 01 的 P0 结论：OpenCode TUI 工作期间整体卡顿、变更面板点击无响应与风扇噪声的主因是**文件树 watcher 驱动的 `force=true` 全量重扫风暴**（H3），而非终端解析或渲染单点问题。修复位于 `frontend/src/app/stores/actions/editorActions.ts`：

- 文件面板不可见时不触发自动全量树刷新；
- 每工作区同一时刻最多一轮自动树刷新，在途批次合并；
- 超过 25,000 节点的树跳过自动全量跟手，保留手动刷新。

终端层在迁移到 libghostty-vt 后继续保持以下门控职责（作为回归保护）：

- 隐藏会话由后端按 200 ms 间隔节流帧发送，不因切标签空转；
- 动画定时器仅在可见且存在播放中动画时调度；
- 前端仅对可见视图在 rAF 中绘制，隐藏宿主不绘制；
- 前端协议计数接入 `window.__adlPerf`（见第 3 节）。

## 2. 可重复基准

### 2.1 后端引擎/渲染/帧编码合成吞吐

```powershell
cargo run -p adl-server --example terminal_perf_bench
# 可选帧数：$env:TERMINAL_BENCH_FRAMES = '500'
```

工作负载：90x42 全屏备用屏幕 TUI，每帧标题 + 状态行 + 进度百分比 + 日志行 + 清行（`ESC[K`），共 200 帧（约 485 KiB 输入）；测量 `Terminal::write`、`RenderState::update`、`render.frame`/`dirty_frame` 与 `encode_render_frame` 的总耗时、单帧 p95/max 与编码吞吐。打印行格式固定，便于跨提交对比。

2026-12-22（slot-1，dev profile，`target\debug\examples\terminal_perf_bench.exe`）基线输出：

```text
terminal_perf_bench frames=200 rendered=200 full=1 partial=199 dirty_false=0 elapsed_ms=193.18 avg_frame_ms=0.923 p95_frame_ms=1.023 max_frame_ms=2.228 frames_per_s=1035.3 input_bytes=496753 encoded_bytes=9504551 mb_per_s=2.45
```

工单 12 清理后的最终架构快照重跑（2026-12-22）：

```text
terminal_perf_bench frames=200 rendered=200 full=1 partial=199 dirty_false=0 elapsed_ms=190.79 avg_frame_ms=0.912 p95_frame_ms=0.961 max_frame_ms=1.267 frames_per_s=1048.3 input_bytes=496753 encoded_bytes=9504551 mb_per_s=2.48
```

### 2.2 前端渲染/帧处理回归

```powershell
pnpm --dir frontend run test:one -- \
  src/app/components/terminal/__tests__/TerminalView.test.tsx \
  src/app/features/terminal/__tests__/terminalPerfCounters.test.ts \
  src/app/features/terminal/renderer/terminalRenderer.test.ts
```

覆盖：帧/字节/flush 计数、会话卸载清理、隐藏会话不绘制、Canvas2D/WebGL2 图层与图片缓存释放、语义层节流与隐藏跳过。

## 3. 性能与诊断遥测字段（新终端链路口径）

`window.__adlPerf.snapshot()` / `perf-logs-*.jsonl` 中每个样本（`PerfSample`）除应用级 `heapUsedMb` / `domNodes` / `longTask*` / `eventLoopLagMs` 外，`terminals` 字段由 `terminalPerfCounters.ts` 提供。长测时每 10 秒一行样本，可用 Agent 直接读取 JSONL 做时间线分析：

- 启用（仅本地测试构建/dev）：`ADL_PERF_TELEMETRY=1` 或 `--perf-telemetry` 启动；或运行中控制台执行 `window.__adlPerf.start(10000)`。
- 落点：桌面为 `<数据根>/logs/perf-logs-*.jsonl`（dev 为仓库根 `.adl-logs/`；`dev:preview` 为 `<仓库根>/.adl-logs/perf-logs-*.jsonl`），2 小时窗口、单文件 16 MiB 分片、保留最近 12 个文件。
- 隐私：只含计数/尺寸/时间戳，不含按键文本、输入内容、命令、URL 或凭据。

### 3.1 `terminals` 字段表

| 字段 | 口径 / 判读 |
| --- | --- |
| `terminals.totals.frameCount` / `byteCount` | 前端接收并应用的渲染帧数量 / 可见单元格文本长度之和（UTF-16 码元，输出量代理） |
| `terminals.totals.flushCount` / `flushByteCount` / `maxFlushMs` | 实际执行 `renderer.render` 的绘制次数、对应文本字节、单次最大绘制耗时（ms）；`flushCount` 长时间不随 `frameCount` 增长说明视图被判定隐藏或绘制未执行 |
| `terminals.sessions[].hidden` | 新 `TerminalView` 的 `hostVisible`/文档可见性状态；隐藏会话不绘制、语义层不更新，`frameCount` 可由后端 200 ms 节流帧继续增长 |
| `terminals.sessions[].backlogBytes` / `inFlightBytes` | 新架构无前端写队列，恒为 0（保留字段兼容） |
| `terminals.pool.size` | xterm 已移除，恒为 0（保留结构兼容） |
| `totals.inputKeyCount` / `inputKeyChars` | 经 `sendKey` 发送的按键次数 / 随按键携带的可打印字符数 |
| `totals.inputTextCount` / `inputTextChars` | 经文本通道发送的次数 / 字符数（输入法提交、输入事件、失焦补发） |
| `totals.inputPasteCount` / `inputPasteChars` | 粘贴次数 / 字符数 |
| `totals.inputComposingSkipCount` | `keydown` 因 `isComposing` / `composingRef` / keyCode 229 被跳过（交给 IME）的次数 |
| `totals.focusGainCount` / `focusLostCount` | 隐藏 textarea 获得 / 失去焦点次数（真实点击终端后应出现 gain，且不会紧接立刻 lost） |
| `totals.compositionStartCount` / `compositionUpdateCount` / `compositionEndCount` | 输入法组字开始 / 更新 / 结束次数；`skip` 增长但 `end` 不增长可提示组字状态卡住 |
| `totals.resizeRequestCount` | 节流器 settle 后提交给后端的网格 resize 次数 |
| `totals.rendererResizeCount` | 画布 backing store 实际重设尺寸次数（含拖拽冻结期按新宿主尺寸的即时重设） |
| `totals.rendererFallbackCount` | WebGL2 创建失败或上下文丢失后回退 Canvas2D 的次数 |
| `totals.protocolErrorCount` / `wsErrorCount` / `wsReconnectCount` / `errorFrameCount` | WS 二进制/JSON 解码失败、WS error、计划重连、后端 `error` 控制帧次数（接自 `pty-ws.ts` 诊断钩子） |
| `terminals.sessions[]` 同名字段 | 按会话累计的输入/焦点/组字/尺寸/渲染计数；`lastInputAt` / `lastResizeAt` / `lastRenderAt` 为最近一次时间（epoch ms），`lastFlushAt` 为最近绘制时间 |
| `terminals.sessions[].rendererKind` / `cols` / `rows` | 最近一次绘制的渲染器（`webgl2` / `canvas2d` / `none`）与屏幕网格尺寸 |
| `terminals.sessions[].viewportWidth` / `viewportHeight` / `dpr` / `cellWidth` / `cellHeight` | 最近一次绘制的宿主 CSS 像素尺寸、设备像素比与字体度量单元格尺寸（CSS px） |
| `terminalRate.*` | 本 10 秒窗口增量：`frameDelta/byteDelta/flushDelta` + `inputKeyDelta/inputTextCharsDelta/inputPasteDelta/resizeDelta/rendererResizeDelta/composingSkipDelta` 及 `framesPerSec/bytesPerSec/flushesPerSec`；首次样本为 `null` |

### 3.2 Agent 长测读日志分析配方

1. 取最近 `perf-logs-*.jsonl`，按 `at`/`uptimeMs` 展开时间线；先看 `eventLoopLagMs` / `longTaskDeltaMaxMs` / `heapUsedMb` / `domNodes` 是否随运行单调恶化，再对照终端计数窗口差分（`totals` 或 `terminalRate`）。
2. **输入链路**：用户操作后若 `inputKeyCount` / `inputTextCount` 不增长 → 焦点未进入隐藏 textarea 或事件被拦截（查 `focusGainCount`/`focusLostCount` 是否配对、`inputComposingSkipCount` 是否异常增长）；若计数增长但 `frameCount` 无对应新帧或 `errorFrameCount`/`wsErrorCount` 上升 → 查 WS/后端日志（`adl-server-logs*.txt` 的 `terminal engine PTY write failed`、`pty_ws: command failed`）。
3. **IME 链路**：`compositionStart/Update/End` 应成组出现且 `compositionEnd` 后 `inputTextChars` 增加；`inputComposingSkipCount > 0` 且紧接着没有 `compositionEndCount` 增长，通常表示组字态未复位。
4. **尺寸/拉伸**：拖拽面板期间 `rendererResizeCount` 随宿主尺寸变化即时增长，`resizeRequestCount` 只在 120 ms settle 后增长；尺寸稳定后应满足 `cols = floor(viewportWidth / cellWidth)`、`rows = floor(viewportHeight / cellHeight)`，`cellWidth` 应为实测 advance 而非向上取整整数（如 13px 字体 7.617 而非 8）。
5. **渲染健康**：`rendererFallbackCount > 0` 表示设备发生过 WebGL2 降级；`maxFlushMs` 异常高与长任务窗口重叠时说明绘制是当时主线程停顿来源；隐藏会话（`hidden=true`）的 `flushCount` 不应继续增长。


## 4. 真实桌面/OpenCode TUI 验收步骤（需用户确认）

1. 用本地 dev/测试构建启动（自动遥测默认关闭）：`ADL_PERF_TELEMETRY=1 pnpm --dir adlo run dev:tauri`，或在已打开的 dev 实例通过 CDP/DevTools 执行 `window.__adlPerf.start(10000)`。
2. 记录基线：等待首个 10s 样本后执行 `window.__adlPerf.snapshot()`，确认 `terminals.totals.frameCount` 随终端输出增长、`terminals.sessions[].hidden` 与标签切换一致。
3. 打开 1–2 个 OpenCode TUI 终端标签，让 Agent 执行会持续修改文件/运行命令的任务（如 `pnpm test`、批量编辑）；保持右侧变更面板打开并多次点击不同变更文件查看 diff。
4. 观察并记录：变更面板点击到 diff 立即显示、输入/滚动无卡顿、`eventLoopLagMs` 持续 < 50 ms、`longTaskDeltaMaxMs` 无反复长任务、`adl-server` CPU 不因文件写入持续飙升。
5. 切到其他标签使 TUI 隐藏 30 秒：`terminals.sessions[].hidden=true`，`flushCount` 不再增长，`hidden` 会话不再触发绘制；切回后画面正确恢复。
6. 停止采样并导出样本：`window.__adlPerf.stop(); JSON.stringify(window.__adlPerf.samples())`，与工单 01 基线对比（事件循环滞后、长任务、CPU/内存、终端帧/字节速率）。
