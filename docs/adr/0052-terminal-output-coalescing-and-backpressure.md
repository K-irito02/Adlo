# 终端输出合批与有界背压

> 2026-12-22 更新：前端 xterm 解析预算与渲染器相关决定（决定 3、决定 5 及相应 xterm 解析/渲染后果）已随 [ADR 0057](./0057-terminal-engine-libghostty-vt.md) 迁移到 libghostty-vt + 自建渲染器而废止；PTY 层合批与 WS 出站有界背压（决定 1、2）继续有效。

## 背景

ConPTY 透传模式下，子进程每写一次控制台就对应一次很小的 PTY 读取。2026-12-13 在真实 PTY 上实测 `cmd type`：2.39 MB 输出被拆成 **14811 个 WS 帧**（平均 161 B/帧），约 **7358 帧/秒**。旧链路每一帧都要在后端做一次 `serde_json` 编码、进入无界队列、由发送任务逐条 `feed` 并各自带一个 5 s 超时定时器；前端再逐帧 `JSON.parse` + 分发 + 写入 xterm。这些工作都在 WebView 主线程上，构建输出或 TUI 重绘时会持续抢占输入与悬停反馈。

同一链路还有两个结构性问题：出站队列无界（前端消费不过来时内存与延迟一起失控），以及所有会话共享同一主线程且后台标签不降级（一个标签刷屏会挤掉可见标签的解析时间）。

## 决定

1. **PTY 层合批**：`adl-pty` 把输出攒成 ≤32 KiB / ≤8 ms 的批（硬上限 256 KiB）再交给 emitter；会话结束先发尾批、再发 `terminated`。
2. **WS 出站有界**：`/pty` 连接的出站通道固定容量 256 帧；队满时 `emit_output` 等待，背压沿「WS 队列 → PTY 读取 → OS 管道」传导到子进程，而不是把内存堆成无界。发送任务整批 `feed` + 一次 `flush`，每批只建一个超时定时器；连接收尾先 kill 本连接创建的会话，再等发送任务结束。
3. **前端按会话给预算**：每个会话每帧最多解析 256 KiB（可见）/ 8 KiB（不可见）；不可见会话积压达到 2 MiB 时回落到可见预算（宁可多花 CPU 也不破坏终端状态）。每会话待写内存上限 4 MiB，只在 rAF 被节流时作安全阀。预算切分不得撕开 UTF-16 代理对。
4. **保留可核对的计数**：生产构建保留每会话帧数/字节/落地耗时/积压/可见性，并提供 `window.__adlPerf` 手动入口。默认采样策略先由 [0055 性能遥测默认自动采样并写有界滚动日志](./0055-auto-perf-telemetry-rolling-log.md) 取代为默认自动采样，后由 [0056 性能遥测默认关闭，仅本地测试构建显式 opt-in](./0056-perf-telemetry-off-by-default-local-opt-in.md) 改为默认关闭、仅本地/dev 构建显式请求时启动；2026-12-23 由 [0060 本地测试构建默认开启性能遥测](./0060-local-test-build-autoperf-telemetry-default-on.md) 修订为本地测试构建默认开启、dev 仍显式请求、正式发布编译期关闭。长时退化必须在真实使用里用数据判定，不靠感觉。
5. **本轮不改渲染器**：shell 继续用 DOM 渲染器；「按输出速率切 WebGL」留作后续按实测数据决定的选项。

## 备选

- **只在前端合批**：帧数与 JSON 编解码仍在，线上字节还有约一半是每帧 JSON 头开销。
- **保留无界队列、按需丢弃最旧帧**：丢弃会切断转义序列/代理对，终端状态不可恢复。
- **对慢消费者直接断开**：会把「前端一时忙」放大成会话丢失。
- **立刻把 shell 切到 WebGL**：resize 时画布与纹理不同步会产生黑帧，需要额外规避；先用预算与合批观察收益。
- **PTY 子进程降优先级**：能明显减轻全量构建对界面的影响，但会让构建变慢；作为可选设置另行评估。

## 后果

- 交互延迟增加不超过 8 ms（半帧量级）；批内按到达顺序拼接，转义序列可跨 `write` 边界，xterm 解析器状态不丢。
- 前端消费不过来时，产生输出的子进程会自然变慢（终端应有的背压），输入回显在该窗口内也会等待；这是「不丢数据」的代价。
- 不可见标签的解析落后于真实输出，切回后按可见预算快速追平；积压超过 2 MiB 时回落到全速，避免降级把状态憋坏。
- 实测同一负载：帧数 14811 → 75、帧速率 7358/s → 46.9/s、线上字节 2.39 MB → 1.18 MB、端到端 2013 ms → 1600 ms。
- 长时退化（数小时后变慢）由 ADR 0056 起、ADR 0060 修订的自动性能遥测（本地测试构建默认开启，dev 显式 opt-in，写入有界滚动日志）取证；探针与采集流程见 [自动性能遥测交接文档](../performance/auto-perf-telemetry-handoff.md) 与 [性能实测手册](../performance/v0.1.6-terminal-perf-test.md)。

## 相关

- 代码：`adlo/crates/pty/src/coalesce.rs`、`adlo/crates/pty/src/session_manager.rs`、`adlo/crates/server/src/pty_ws.rs`、`adlo/frontend/src/app/features/terminal/terminalPerfCounters.ts`、`adlo/frontend/src/app/utils/appPerfMetrics.ts`
- 架构：[terminal.md](../architecture/features/terminal.md#输出合批与背压)
- 实测手册：[v0.1.6-terminal-perf-test.md](../performance/v0.1.6-terminal-perf-test.md)；自动遥测：[auto-perf-telemetry-handoff.md](../performance/auto-perf-telemetry-handoff.md)
- 前序决策：[0051 终端拖拽缩放冻结网格](./0051-terminal-resize-freeze-and-cursor-reflow.md)、[0050 终端 PTY 使用随包 OpenConsole](./0050-terminal-pty-uses-bundled-openconsole.md)
