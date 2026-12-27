# 终端 resize 等待 PTY 确认并先排空旧几何输出

## 背景

终端迁移到 libghostty-vt 后按 ADR 0058 连续提交 resize。旧链路中引擎收到 `Resize` 立即改本地网格并发送异步 `PtyOp::Resize`，PTY reader 收到 `PtyCommand::Resize` 也不先排空旧几何输出：合批器里最多 8 ms / 32 KiB 的输出、被 `select!` 取消的在途阻塞读取已完成的结果，以及输出管道里已缓冲的字节，都可能在 PTY 实际 resize / 引擎切网格之后才到达并被按新网格解析，导致 TUI 残留字符与列错位（2026-12-27 用户复现 OpenCode TUI 多出孤立字符、输入框竖条错开与中文缺字）。

## 决定

1. **引擎等 PTY 确认再切网格**：`EngineCommand::Resize` 只记录待应用 resize 并发送 `PtyOp::Resize`，不立即调用本地 `engine.resize`、不置强制帧；收到 `ResizeApplied`（含成功/失败）后才按既有单元格度量调整本地网格并置强制全量帧，失败时记录 warn 且不切网格。
2. **reader 先排空旧几何输出再应用 PTY resize**：处理 `PtyCommand::Resize` 时先投递合批器中的旧输出，再在同一把 master 锁内排空旧几何输出：
   - 已完成的取消/在途读取结果（`Ready`）一律先投递；
   - 无在途读取时同步读空输出管道已缓冲的字节，直到管道报告为空；该同步排空受 50 ms wall-clock 预算约束，避免持续输出叠加背压时长期持有 master 锁阻塞 resize 与写入；
   - 在途读取时以 5 ms wall-clock 预算（1 ms 轮询）等待阻塞读取落地；**不探测同步管道**（`PeekNamedPipe` 会与在途 `ReadFile` 串行互锁，2026-12-28 集成 `pty_ws` resize 用例实测卡死）；
   - 各退出路径在返回前都复检一次 `Ready`，避免状态检查间隙完成的读取落到确认之后。
3. **明确 resize 后流边界**：resize 时管道无可读字节的阻塞读取、超过等待预算仍未落地的在途读取，以及同步排空超预算后剩余的缓冲字节，属于 resize 后的输出流。满足边界后才调用 `m.resize` 并回传 `ResizeApplied` 确认。
4. **vendored 补丁与源码锁**：`crates/rust-pty` 补丁 4 在 `WindowsPtyMaster` 上提供只读/排空能力（`take_ready_read`、`read_in_progress`、`read_available_now`）；`VENDORED.md` 记录补丁与同步步骤，`crates/pty/tests/conpty_passthrough.rs` 锁定 vendored helper 与 reader resize 路径的调用顺序。

## 考虑过的替代方案

- **只 flush 合批器**：不够；在途阻塞读取完成的结果与管道已缓冲字节仍在 resize 后到达并按新网格解析（实测 R1 审查多轮暴露）。
- **固定迭代次数排空（如 64 轮 `yield_now`）**：既可能在耗尽时带着可读/在途字节 resize，也无法拦住高速持续输出；改为 wall-clock 预算与直到管道为空的同步排空。
- **引擎先切网格再补全量帧**：旧几何输出仍会按新网格解析，残留不会自行覆盖。
- **无上限等待所有旧输出**：持续输出叠加有界队列背压会使持锁 resize 循环长期不返回，用户输入排队挂起；用 5 ms 在途等待与 50 ms 同步排空预算换取有界等待，并把剩余输出界定为 resize 后流。
- **在途读取时用 `PeekNamedPipe` 预检管道可读**：Windows 同步管道会把 `PeekNamedPipe` 排在在途 `ReadFile` 后面，空管道 resize 会永久互锁；因此不做探测，只短暂等待读取落地，超时按 resize 后流处理。

## 后果

- resize 多一次 reader 确认往返；确认前的旧几何输出按旧网格解析，确认后引擎切网格并发送强制全量帧。
- 高输出场景下 50 ms 同步排空预算耗尽或在途读 5 ms 内未落地的剩余字节按 resize 后流处理（边界写入 `PtyEventEmitter::emit_resized` 与 `drain_before_resize` 文档），以换取 resize/输入不被无限阻塞。
- 新增 helper 单测覆盖在途读等待、退出前复检、`Ready` 竞态、无固定上限读空与预算退出；引擎用例锁定 ack 前旧网格解析、ack 后新网格裁切；`conpty_passthrough` 源码锁防重新 vendor 静默丢失排空能力。

## 相关

- 前序：[0050 终端 PTY 使用随包 OpenConsole](./0050-terminal-pty-uses-bundled-openconsole.md)、[0052 终端输出合批与有界背压](./0052-terminal-output-coalescing-and-backpressure.md)、[0057 终端引擎迁移到 Rust 原生 libghostty-vt](./0057-terminal-engine-libghostty-vt.md)、[0058 终端连续 resize 与滚动交互按 Ghostty 模型收敛](./0058-terminal-continuous-resize-and-smooth-scroll.md)
- 架构：[terminal.md](../architecture/features/terminal.md#resize-顺序与-pty-确认)
- 沉淀：[terminal-resize-ack-drain-2026-12-27.md](../knowledge-base/interaction/terminal/terminal-resize-ack-drain-2026-12-27.md)
- 进度记录：[progress-2026-12-27-220848.md](../root-cause-to-close/2026-12/progress-2026-12-27-220848.md)
