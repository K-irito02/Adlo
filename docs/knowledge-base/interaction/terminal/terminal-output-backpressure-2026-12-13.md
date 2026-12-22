# 终端输出合批与背压：一次「一个终端跑构建，其它终端一起卡」的定位记录（2026-12-13）

> 状态：**已修复并实测**（v0.1.6 起）。决策见 [ADR 0052](../../../adr/0052-terminal-output-coalescing-and-backpressure.md)；
> 链路表见 [terminal.md](../../../architecture/features/terminal.md#输出合批与背压)；实测手册见
> [v0.1.6-terminal-perf-test.md](../../../performance/v0.1.6-terminal-perf-test.md)。

## 症状

- 在一个终端标签跑全量构建（`pnpm dev:tauri`）时，另一个标签里的 OpenCode TUI 输入与动效明显延迟；
- 应用其它 UI 看起来正常；
- 连续使用数小时后整体变慢（hover 反馈延迟、终端卡顿）。

## 定位

先分清「机器资源竞争」与「应用管线放大」：全量 cargo 重建吃满 CPU/IO 是操作系统调度，
任何终端都躲不开；能修的是**输出管线上的放大结构**。

真实 PTY 探针（临时数据目录起 `adl-server`，WS 直连 `/pty`，`cmd type` 输出 2.39 MB）：

| 指标 | 旧链路 |
| --- | --- |
| WS 帧数 | **14811** |
| 平均帧 | 161 B |
| 帧速率 | **7358 帧/秒** |
| 线上字节 | 2.39 MB（其中约一半是每帧 JSON 头） |

ConPTY 透传下 1 行输出 ≈ 1 次很小的读取；旧实现每块都 `serde_json` 编码、进**无界**队列、
每条消息再套一个 5 s 超时定时器，前端逐帧 `JSON.parse` + 分发 + `scanOsc99` + xterm 写入。
这些工作全在 WebView 主线程上，洪峰时就是每秒数千次打断。

## 修法（要点）

1. PTY reader 按 32 KiB / 8 ms 攒批（硬上限 256 KiB），EOF 前先发尾批再发 `terminated`；
2. WS 出站通道改**有界**（256 帧）：队满时 `emit_output` 等待 → 背压到 PTY 读取 → 子进程变慢，
   而不是把内存堆成无界；发送任务整批 `feed` + 一次 `flush`；
3. 前端每会话预算：可见 256 KiB/帧、不可见 8 KiB/帧（积压 ≥2 MiB 回落可见预算）；
   预算切分避开 UTF-16 代理对；
4. 生产保留轻量计数 + `window.__adlPerf`（自动遥测自 2026-12-20 起默认关闭、仅本地测试构建/dev 显式 opt-in 时写滚动 JSONL，见 [auto-perf-telemetry-handoff.md](../../../performance/auto-perf-telemetry-handoff.md)），用于真实场景取证。

修复后同一负载：**75–100 帧** / 约 50 帧每秒 / 线上 1.18 MB / 端到端 2013 → 1600 ms。

## 踩过的坑

- **只修前端不够**：帧数与 JSON 头开销在编码前就产生了，线上字节仍有一半是帧开销。
- **无界队列 + 慢消费者**：内存与延迟一起涨，而且旧会话的帧会排在 TUI 帧前面，表现为「TUI 卡但界面正常」。
- **`isConnected` 不等于可见**：右面板各工具页是「常驻挂载 + `hidden` 属性」切换，切到文件/变更面板时终端仍在文档里；
  只按 `isConnected` 判可见会让隐藏终端继续按 256 KiB/帧解析。判据改为 `isConnected && closest('[hidden]') === null`。
- **折叠态是已知边界**：右面板折叠（grid 轨道归零 + `adl:ui.rightCollapsed` 持久化）不命中 `[hidden]`，
  仍按可见预算解析；不补零尺寸测量是因为 `clientWidth` / `getBoundingClientRect` 会强制布局，每帧代价更高。
- **后续（2026-12-15）**：`closest` 判定已撤销；右面板把 `activeRightTool` / `collapsed` 作为 `hostVisible` 传给窗格，写入预算只消费这个显式输入。
- **计数要有生命周期**：按 sessionId 计数时，rekey（kill→重新激活复用窗格）必须迁移/丢弃旧键，
  否则每次重启留一条，长时使用后快照被污染。
- **测试不能只调私有方法**：`write()` 在 TEST 环境原本绕过缓冲直写，私有 helper 用例删掉生产接线仍全绿；
  改为「TEST 入队后立即按同一预算落地」，公共入口用例才锁得住接线。

## 下次怎么复现与取证

- 帧数/均值法：同一 `cmd type` 负载，合批正常时平均帧为 KiB 级；无合批时接近行数、均值数百字节。
- 长时退化：自动遥测默认关闭；本地测试构建/dev 显式开启（`ADL_PERF_TELEMETRY=1` / `--perf-telemetry`）时写 `<数据根>/logs/perf-logs-*.jsonl`（10s 一条、2h 窗、保留 12 个文件，判读见 [auto-perf-telemetry-handoff.md](../../../performance/auto-perf-telemetry-handoff.md)）；仍可手动 `window.__adlPerf.start(10000)` 后在真实使用中复现，导出 `snapshot()` + `samples()`；
  重点看 `heapUsedMb` 是否单调、`eventLoopLagMs` / `maxEventLoopLagMs`、`longTaskDelta*` / `longTaskMaxMs`、每会话 `frameCount` / `byteCount` / `hidden` / `maxFlushMs` 与 `terminalRate`（迁移到 libghostty-vt 后字段口径见现行性能文档）。
- 排障时先确认连接的不是别的实例：`pnpm --dir adlo run dev:status`。
