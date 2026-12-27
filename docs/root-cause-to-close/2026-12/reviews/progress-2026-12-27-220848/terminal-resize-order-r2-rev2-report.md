## 范围

- scope：terminal-resize-order
- phase：r2
- rev：2
- 审查文件：`adlo/crates/pty/Cargo.toml`、`adlo/crates/pty/src/session_manager.rs`、`adlo/crates/pty/tests/conpty_passthrough.rs`、`adlo/crates/rust-pty/VENDORED.md`、`adlo/crates/rust-pty/src/windows/async_adapter.rs`、`adlo/crates/server/src/terminal_engine.rs`（其余文件只读上下文）
- 需求真源：`docs/root-cause-to-close/2026-12/progress-2026-12-27-220848.md` 事项 2
- 轮次性质：R2 rev2 复审（上轮 F1 定向确认 + 清理审查与双轴复核）

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- R2 rev1 的 F1（reader resize 分支持锁前 `take_pending_output` 与锁内 `drain_before_resize` 重复排空，属根因修复后的多余防御/死代码）— **已关闭**：
  - reader `Resize` 分支现在只保留 `coalescer.take()` 投递（`session_manager.rs:440-442`），随后同一把 master 锁内直接 `drain_before_resize(m, emitter.as_ref(), &sid).await`（`:446-451`）再 `m.resize`（`:452`），不再有锁外额外取 `Ready` 的路径；`drain_before_resize` 首步 `drain_ready_reads`（`:110`）仍覆盖取消/在途读取留下的 `Ready` 结果（与 rev1 所述语义一致）。
  - 全仓 grep `take_pending_output|pending_output|take_pending_output_from_master` 零命中：`PtySession` trait 方法、`RustPtySessionImpl` 实现/helper、`FakePtySession`/`OrderProbeSession` 对应方法与字段均已删除，无残留引用或重导出。
  - 测试改造到位：`drains_completed_cancelled_read_before_resize` 已替换为 helper 层 `drain_before_resize_emits_ready_result_left_by_cancelled_read`（`:1055-1065`），用 `ScriptedDrainSource` 初始 `Ready` 结果断言 `drain_before_resize` 返回前已投递该输出（删除 `drain_ready_reads` 首轮调用或该分支会变红）；reader 层保留 `flushes_coalesced_old_output_before_applying_pty_resize`（`:1027-1053`）锁定「coalescer 旧输出先于 PTY resize 确认（此处为 fake master=None 的 `resized_error`）」，用例标题/注释与断言一致。
  - 注释同步：resize 分支 `:437-439` 与 `:449-450` 已去除「已取消读取」的旧锁外步骤表述，改为「先投递合批器输出、再锁内排空取消/在途读取与管道缓冲、最后调整 PTY 尺寸」，与最终代码逐句相符。`conpty_passthrough.rs` 源码锁未引用被删符号，所需 needle（四个 adapter helper 与 `drain_before_resize` 的调用顺序）仍全部在源码中存在。

## 新增发现

- 无。

## 记录不修

- R2 清理复审（rev2 全量复核）：`session_manager.rs` 的 `ResizeDrainSource`/`drain_before_resize`/`drain_ready_reads`、`emit_resized` 契约文档已逐句对照实现，无死代码/冗余守卫/根因后多余防御；`drain_before_resize` 循环末尾无条件复检是 R1 F1（状态检查间隙落地 `Ready`）的必需逻辑且有脚本化用例锁定，非多余防御。`async_adapter.rs` 四个 `pub fn`（`take_ready_read` / `read_in_progress` / `output_bytes_available` / `read_available_now`）均经 `ResizeDrainSource` 生产实现消费，无死 `pub`；`available_bytes` 仅被同类两处使用。`read_available_now` 在 `ERROR_BROKEN_PIPE`（109）返回 `Ok(Some(Vec::new()))`（对齐 `poll_read` 的 EOF 语义），在 helper 中落入 `Ok(_)` 分支后走出口复检退出，行为正确（可选：文档可补一句 EOF 空块说明，不阻塞）。
- 日志复核：新增日志均为 debug 级且位于 resize 降级/等待预算耗尽/排空失败边界（`session_manager.rs:82-86`、`:118-122`、`:136-142`、`:145-149`）或 resize 排障进度点（`terminal_engine.rs:1142-1147`、`:1160-1164`，progress 验证日志）；无应删/降级项。`terminal_engine.rs:1153` 的 warn（reader 实际 `m.resize` 失败经 ack 回传）与 `:250-254` 的 debug（`pty_writer.resize` 入队失败）是两条不同失败路径，均属正当错误处理。
- `terminal_engine.rs` `ResizeApplied` 的成功分支忽略 ack 自带的 `cols`/`rows` 而用 FIFO 队首 `queued_cols/queued_rows`，失败分支用 ack 值记 warn；字段均有读取点（非死字段），reader 按命令顺序逐个确认，FIFO 对齐成立。`VENDORED.md` 补丁 4 摘要与同步步骤 grep 模式与实际 `pub fn` 名称匹配，无旧符号引用。
- `terminal_engine.rs:248-256` / `:1148` 对 `PtyOp::Resize` 发送或 `pty_writer.resize` 失败仅记 debug、不回传 `ResizeApplied`，对应 `pending_resizes` 条目永不弹出且后续成功 ack 会错配到旧队首；仅在 PTY 会话已关闭/不存在时出现，属既有降级路径（沿用 R1 记录，留作可选健壮性优化）。
- `session_manager.rs` Resize 分支在持有 master 锁期间 `await emitter.emit_output`（含排空循环内的投递；单次投递在背压下可略超 `RESIZE_DRAIN_PIPE_BUDGET` 截止检查）、helper 的 50ms 预算等待与同步排空；`AsyncSessionManager::kill` 会先 abort reader 释放锁，未发现死锁路径（沿用 R1 记录，可选优化）。
- `VENDORED.md:53-58` 补丁 4 摘要未展开 50ms 同步排空预算；权威边界在 `emit_resized` 与 `drain_before_resize` 文档，沿用 R1 判定为可选措辞补充，不阻塞。
- `session_manager.rs:132-135` 的 `Ok(_)` 分支注释列举了「`Idle` 且管道空」与「状态非 `Idle`（如 `Ready`）」，未提及 `read_available_now` 的 broken-pipe `Ok(Some(Vec::new()))` 也算 `Ok(_)`（行为同为进入出口复检后退出，注释未作排他断言）；可选补充措辞，不阻塞。
- 需求真源 `docs/root-cause-to-close/2026-12/progress-2026-12-27-220848.md` 事项 2 的「修复 / 实现」仍只描述首版 flush + `m.resize`，待 P5 按最终实现同步。
- P5 台账：docs/root-cause-to-close/2026-12/progress-2026-12-27-220848.md 事项 2「修复 / 实现」、测试接缝与验证计数（lib 47 / conpty 5 / windows_compat 2）→ 按最终 `session_manager.rs`（`ResizeDrainSource` / `drain_before_resize` 双预算 + 出口复检 + helper/顺序用例）与 `async_adapter.rs` 排空能力同步

## 结论

- 需修复项：0
- critical/high/medium/low：0 / 0 / 0 / 0
