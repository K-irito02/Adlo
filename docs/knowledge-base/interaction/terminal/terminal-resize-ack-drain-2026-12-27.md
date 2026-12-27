# libghostty-vt 终端 resize 后 TUI 残留：先排空旧几何输出并等 PTY 确认（2026-12-27）

> 状态：**已修复并经用户确认**。决策见 [ADR 0069](../../../adr/0069-terminal-resize-waits-for-pty-ack.md)；架构见 [terminal.md](../../../architecture/features/terminal.md#resize-顺序与-pty-确认)。

## 症状

OpenCode TUI 在窗口或窗格尺寸变化后出现元素残留/错位：输入框上方多出孤立字符，输入框左侧竖条与背景上下错开约 1 列，中文长文本行缺字/多空格。迁移到 libghostty-vt 后仍复现；旧 xterm 时代记录（[terminal-xterm-tui-hardening-2026-12-01.md](./terminal-xterm-tui-hardening-2026-12-01.md)）是同一类「旧几何输出按新网格解析」问题在前端栈的表现，本次根因移到了 PTY 引擎与 reader 顺序。

## 根因

- 引擎线程收到 `EngineCommand::Resize` 立即在本地 `engine.terminal.resize` 并切网格，再异步发送 `PtyOp::Resize`；PTY 实际 resize 与引擎网格不同步。
- PTY reader 收到 `PtyCommand::Resize` 时不先 flush `OutputCoalescer`（最多 8 ms / 32 KiB 旧几何输出），也不排空 `select!` 取消的在途阻塞 `ReadFile` 已完成结果与管道已缓冲字节；这些旧几何输出在 resize 后到达，按新网格解析后留下 TUI 差分无法覆盖的残留。
- TUI 只按差分重绘，残留需要下一次整屏重绘才会消失。

## 修复

1. **引擎延迟切网格**：`EngineCommand::Resize` 只入 `pending_resizes` 并发送 `PtyOp::Resize`；收到 `ResizeApplied` 确认后才按既有单元格度量 `engine.resize` 并置 `pending_force_full`/`need_frame`；失败记录 warn、不切网格。`emit_resized` 确认在 reader 实际 resize 后回传（master 缺失时也带错误确认并退出 reader）。
2. **reader 排空顺序**：收到 `PtyCommand::Resize` 先投递合批器旧输出，再在同一把 master 锁内调用 `drain_before_resize`：
   - 无条件排空已完成的取消/在途读取结果（`take_ready_read`）；
   - 无在途读时用 `read_available_now` 同步读空管道缓冲直到 `PeekNamedPipe` 报告为空，整段受 50 ms wall-clock 预算约束；
   - 在途读以 5 ms 预算、1 ms 轮询等待阻塞读落地；**不得在在途 `ReadFile` 期间调用 `PeekNamedPipe`**，同步管道会串行互锁；
   - 每条退出路径在返回前复检一次 `Ready`；
   - 之后才 `m.resize` 并 `emit_resized`；超预算未落地、管道无可读字节或剩余的缓冲字节按 resize 后流处理。
3. **vendored `rust-pty` 补丁 4**：`WindowsPtyMaster` 增 `take_ready_read` / `read_in_progress` / `read_available_now`；`VENDORED.md` 记录补丁与同步步骤；`crates/pty/tests/conpty_passthrough.rs` 锁定 helper 与 reader 调用顺序。

## 踩过的坑

- **只 flush 合批器不够**：取消的在途 `ReadFile` 结果会留在 `pending_read`，管道缓冲字节也仍在；必须持锁排空并等待在途读落地。
- **`is_read_in_flight()` 的 `Ready` 竞态**：读取可能在顶部排空与状态判断之间从 `InProgress` 变为 `Ready`，此时 `is_read_in_flight()` 返回 false、`read_available_now()` 因非 `Idle` 返回 `Ok(None)`；退出前必须复检 `Ready`，不能把 `Ok(None)` 当管道为空直接 break。
- **固定迭代上限与无上限都不可取**：64 次 `yield_now` 耗尽会带着已可读字节 resize；同步排空完全无上限又会在持续输出叠加背压时长期持有 master 锁阻塞 resize/写入；最终采用两个 50 ms wall-clock 预算并在文档里明确 resize 后流边界。
- **同步管道上的 `PeekNamedPipe` 互锁**：`CreatePipe` 的同步输出管道在后台 `ReadFile` 阻塞时，另一线程调 `PeekNamedPipe` 会排在那个 `ReadFile` 后面永不返回；2026-12-28 集成 `pty_ws_resize_updates_grid_and_emits_matching_frame` 在 `check:all` 中复现（单测 fake source 无真实管道发现不了）。因此取消在途读取期间的管道探测，仅以短 wall-clock 等待 `Ready`，无在途读时才安全地 `read_available_now`。
- **冗余防御清理**：抽出 helper 后排空首步已覆盖已完成读取结果，旧的 `take_pending_output` 调用与 trait/fake 实现属重复路径，R2 清理时删除。

## 验证

- `cargo test -p adl-pty`：lib 47 passed（含 helper 层 6 个排空用例）+ conpty_passthrough 5 passed + windows_compat 2 passed。
- `cargo test -p adl-server --lib terminal_engine`：28 passed（含 `resize_waits_for_pty_ack_so_old_geometry_output_is_not_parsed_on_new_grid`）。
- `cargo clippy -p adl-pty -p rust-pty -p adl-server --all-targets -- -D warnings`、`check:fast`、完整 `check:changed` 通过；桌面 dev 实例真实窗口 resize 日志记录 `resize queued until PTY ack` → `resize applied after PTY ack`，用户确认 TUI 残留/错位消失。

## 相关

- 决策：[ADR 0069](../../../adr/0069-terminal-resize-waits-for-pty-ack.md)、[ADR 0050](../../../adr/0050-terminal-pty-uses-bundled-openconsole.md)、[ADR 0052](../../../adr/0052-terminal-output-coalescing-and-backpressure.md)、[ADR 0057](../../../adr/0057-terminal-engine-libghostty-vt.md)、[ADR 0058](../../../adr/0058-terminal-continuous-resize-and-smooth-scroll.md)
- 架构：[terminal.md](../../../architecture/features/terminal.md)
- 同链路经验：[conpty-openconsole-passthrough-2026-12-11.md](./conpty-openconsole-passthrough-2026-12-11.md)、[terminal-output-backpressure-2026-12-13.md](./terminal-output-backpressure-2026-12-13.md)
- 进度记录：[progress-2026-12-27-220848.md](../../../root-cause-to-close/2026-12/progress-2026-12-27-220848.md)
