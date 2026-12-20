# 性能遥测默认自动采样并写有界滚动日志

> 状态：本决策的默认自动采样与常驻自动写入策略已由 [ADR 0056](./0056-perf-telemetry-off-by-default-local-opt-in.md) 取代（只含度量决定仍有效）。

## 背景

长时使用后的界面变慢 / hover 反馈延迟只在真实长时间使用中暴露与取证；ADR 0052 提供的 `window.__adlPerf` 默认不采样，需要用户临时开调试端口或手工执行命令，问题出现时现场证据容易缺失。2026-12-18 的复审把根因收敛为多条路径的累积放大（hover 全文档扫描、隐藏着陆页 rAF/视频、隐藏 TUI WebGL、无界缓存、同步日志写盘、主线程同步命令、git watcher 与下载监控线程累积等），因此需要一条默认随应用运行、可回看的性能时间线，作为后续真实长时复测的依据。

## 决定

1. **默认自动采样**：前端在非测试环境启动即每 10 秒采集一条性能快照（JS 堆、DOM 节点数、窗口内长任务增量、事件循环滞后与窗口最大值、终端输出速率/积压/池大小），内存环形缓冲保留最近约 2 小时；`window.__adlPerf` 手动入口继续保留。
2. **有界滚动落盘**：桌面端经 Tauri 异步命令、浏览器预览经预览服务同口径路由，追加写入 JSONL；文件名按本地 2 小时时间窗切分，单文件超过 16 MiB 同窗分片，启动与轮转时只保留最近 12 个文件（约 24 小时）；写入失败只在前端告警一次，不阻塞采样与界面。
3. **只含度量**：样本仅包含运行度量、会话计数与终端计数，不包含地址、文件内容、标题文本或凭据。

## 备选

- **维持默认不采样、仅手动开启**：零后台开销、零磁盘占用，但发布版长时问题几乎不会有现场证据；用户需重启或保持调试端口才能采集，复现窗口很容易错过。性能计数仍然保留，只停止自动采样。
- **单一无限增长日志或纯内存环形缓冲**：无限文件长期会撑满磁盘；纯内存重启即丢失，无法在用户反馈卡顿后回溯。按时间窗 + 文件数 + 体积上限滚动落盘兼顾取证与有界。

## 后果

- 发布版长期运行会持续产生少量本地诊断文件（最坏约 12 × 16 MiB），位于有效日志目录的 `perf-logs-*.jsonl`；采样本身只是每 10 秒一次轻量读取，不依赖调试端口或环境变量。
- 字段、滚动口径与写入策略变化时须同步桌面端、浏览器预览与性能手册，避免双端落盘行为漂移。

## 相关

- 取代：[0052 终端输出合批与有界背压](./0052-terminal-output-coalescing-and-backpressure.md) 决定 4 中「默认不采样、不建定时器」的采样策略（其余输出合批与背压决策仍有效）
- 手册：[auto-perf-telemetry-handoff.md](../performance/auto-perf-telemetry-handoff.md)、[terminal.md](../architecture/features/terminal.md#输出合批与背压)、[log-system-manual.md](../development/log-system-manual.md)
- 代码：`adlo/frontend/src/app/utils/appPerfMetrics.ts`、`adlo/crates/adl-logging/src/perf.rs`、`adlo/src-tauri/src/commands/app.rs`、`adlo/frontend/dev/previewWorkspaceService/logging.ts`
