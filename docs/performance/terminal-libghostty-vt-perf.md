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

## 3. 性能遥测字段（新终端链路口径）

`window.__adlPerf.snapshot()` / `perf-logs-*.jsonl` 中 `terminals` 字段在 libghostty-vt 终端下含义：

| 字段 | 新终端口径 |
| --- | --- |
| `terminals.totals.frameCount` | 前端接收并应用的渲染帧数量（`TerminalRenderFrame`） |
| `terminals.totals.byteCount` | 渲染帧中可见单元格文本长度之和（UTF-16 码元，作为输出量代理） |
| `terminals.totals.flushCount` / `flushByteCount` / `maxFlushMs` | 实际执行渲染绘制 `renderer.render` 的次数、对应帧文本字节与单次最大耗时（ms） |
| `terminals.sessions[].hidden` | 新 `TerminalView` 的 `hostVisible`/文档可见性状态（通过 `setTerminalSessionHidden` 写入） |
| `terminals.sessions[].backlogBytes` / `inFlightBytes` | 新架构无前端写队列，默认 0；旧 xterm 池字段在清理前仍保留兼容 |
| `terminals.pool.size` | 旧 xterm 实例数；新终端视图数量可通过 `sessions` 中非零条目观察 |

## 4. 真实桌面/OpenCode TUI 验收步骤（需用户确认）

1. 用本地 dev/测试构建启动（自动遥测默认关闭）：`ADL_PERF_TELEMETRY=1 pnpm --dir adlo run dev:tauri`，或在已打开的 dev 实例通过 CDP/DevTools 执行 `window.__adlPerf.start(10000)`。
2. 记录基线：等待首个 10s 样本后执行 `window.__adlPerf.snapshot()`，确认 `terminals.totals.frameCount` 随终端输出增长、`terminals.sessions[].hidden` 与标签切换一致。
3. 打开 1–2 个 OpenCode TUI 终端标签，让 Agent 执行会持续修改文件/运行命令的任务（如 `pnpm test`、批量编辑）；保持右侧变更面板打开并多次点击不同变更文件查看 diff。
4. 观察并记录：变更面板点击到 diff 立即显示、输入/滚动无卡顿、`eventLoopLagMs` 持续 < 50 ms、`longTaskDeltaMaxMs` 无反复长任务、`adl-server` CPU 不因文件写入持续飙升。
5. 切到其他标签使 TUI 隐藏 30 秒：`terminals.sessions[].hidden=true`，`flushCount` 不再增长，`hidden` 会话不再触发绘制；切回后画面正确恢复。
6. 停止采样并导出样本：`window.__adlPerf.stop(); JSON.stringify(window.__adlPerf.samples())`，与工单 01 基线对比（事件循环滞后、长任务、CPU/内存、终端帧/字节速率）。
