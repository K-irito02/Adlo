## 范围

- scope：terminal-resize-order
- phase：r1
- rev：5
- 审查文件：`adlo/crates/pty/Cargo.toml`、`adlo/crates/pty/src/session_manager.rs`、`adlo/crates/pty/tests/conpty_passthrough.rs`、`adlo/crates/rust-pty/VENDORED.md`、`adlo/crates/rust-pty/src/windows/async_adapter.rs`、`adlo/crates/server/src/terminal_engine.rs`（其余文件只读上下文）
- 需求真源：`docs/root-cause-to-close/2026-12/progress-2026-12-27-220848.md` 事项 2

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- 上轮 F1（medium，`!is_read_in_flight()` 分支把刚完成的 `Ready` 误判为无在途读，经 `read_available_now()` 非 `Idle` 返回 `Ok(None)` 直接 break，未复检 `Ready`）：**已关闭**。`drain_before_resize`（`session_manager.rs:102-162`）已改为统一出口复检：`Ok(_)`（`:132-135`）与 `Err`（`:136-142`）不再直接 `break`，全部落到 `:155-160` 的出口 `drain_ready_reads`，投递新 `Ready` 时 `continue` 回到循环；`else { continue; }`（`:151-153`）是已投递 `Ready` 后的继续，不是退出路径，所有 `break` 都经过出口复检。`async_adapter.rs:138-144` 的 `read_available_now` 文档已写明非 `Idle`（如遗留 `Ready`）也返回 `Ok(None)`，并要求调用前后排空 `take_ready_read`、`read_in_progress()` 为真时不得调用；helper 文档 `:94-96` 与实现一致（生产调用顺序满足该约束，drain 期间只有后台任务 `InProgress → Ready` 转移，不会再进入 `InProgress`）。**删除性推演**：新增用例 `drain_before_resize_catches_ready_result_landing_after_in_flight_check`（`:986-997`）中首轮 `take_ready_result` 返回 `None`，`is_read_in_flight` 翻转出 `Ready` 后返回 `false`，`read_buffered_now` 返回 `Ok(None)`；回退为 rev4 的 `Ok(_) => break` 会跳过出口复检，断言 `READY_AFTER_CHECK` 取空变红，当前实现经出口复检投递后通过。既有 `drain_before_resize_catches_read_landing_during_final_recheck`（`:974-984`）仍锁定出口复检，删掉 `:157` 复检即漏投 `LANDED_LATE` 变红。

- 上轮 F2（low，无在途读时同步排空循环无时间/字节上界，持续输出叠加背压可长期持有 master 锁）：**已关闭**。新增 `RESIZE_DRAIN_PIPE_BUDGET`（50ms，`:64-65`）与 `pipe_drain_started`（`:108`、`:125-126`），同步排空每轮先检查预算，耗尽后记录 debug（`:144-150`，文案明确剩余输出按 post-resize 处理）并落到出口复检后结束循环；`PtyEventEmitter::emit_resized` 契约（`:173-178`）与 helper 文档（`:97-101`）已把「连续输出超过同步排空预算时剩余的缓冲字节」写入 resize 后流边界。`RESIZE_DRAIN_WAIT_BUDGET` 的在途读分支行为（`:112-123`）保持不变。**删除性推演**：新增用例 `drain_before_resize_bounds_continuous_buffered_output_by_pipe_budget`（`:999-1017`）使用无限 64B 块来源 + 1ms `TickingEmitter` 并暂停时钟；删掉预算判断（恢复每轮必读）后虚拟时钟以 1ms/轮推进直至外层 1s `timeout`，`expect` 失败变红；当前实现在约 50ms 虚拟时间返回（50 次投递、3200B），断言已投递部分数据且远小于无限量成立。既有 `drain_before_resize_drains_buffered_pipe_bytes_without_iteration_cap`（`:1019-1035`）在 70 块真实时钟下于预算内读空，仍通过。单次 `emit_output().await` 的耗时不计入截止时间（持有 master 锁 await 的既有边界）见「记录不修」，不影响本轮修复的循环有界性。

## 新增发现

- 无。Spec 轴：对照需求真源事项 2 的修复/实现与测试接缝，coalescer flush → `take_pending_output` → 持锁 `drain_before_resize` → `m.resize` → `emit_resized` 确认 → 引擎收到 `ResizeApplied` 才切网格的链路完整，F1/F2 修复与文档/契约同步到位；未发现新增行为偏差或范围蔓延。Standards 轴：新增 vendored `pub fn` 均有文档且存在跨 crate 消费方（`ResizeDrainSource` impl），无死代码/仅测试 `pub` 包装；测试标题/注释与断言一致；新增注释（helper / budget / `emit_resized` / `async_adapter`）与实现逐句相符；`terminal_engine.rs`、`Cargo.toml`、`conpty_passthrough.rs`、`VENDORED.md` 与 rev4 一致，未发现新问题。

## 记录不修

- `terminal_engine.rs:248-256` / `:1148` 对 `PtyOp::Resize` 发送或 `pty_writer.resize` 失败仅记 debug、不回传 `ResizeApplied`，对应 `pending_resizes` 条目永不弹出且后续成功的 ack 会错配到旧队首；仅在 PTY 会话已关闭/不存在时出现，属既有降级路径，留作可选健壮性优化。
- `session_manager.rs` Resize 分支在持有 master 锁期间 `await emitter.emit_output`（含同步排空循环内的投递；单次投递在背压下可略超 `RESIZE_DRAIN_PIPE_BUDGET` 截止检查）、helper 的 50ms 预算等待与同步排空；`AsyncSessionManager::kill` 会先 abort reader 释放锁，未发现死锁路径，仅作可选优化记录。
- `VENDORED.md:53-58` 补丁 4 摘要写「同步读空管道已缓冲字节」未展开 50ms 同步排空预算；权威边界在 `emit_resized` 与 `drain_before_resize` 文档，此处为可选补充措辞，不阻塞。
- 需求真源 `docs/root-cause-to-close/2026-12/progress-2026-12-27-220848.md` 事项 2 的「修复 / 实现」仍只描述首版 flush + `m.resize`，待 P5 按最终实现同步。
- P5 台账：docs/root-cause-to-close/2026-12/progress-2026-12-27-220848.md 事项 2「修复 / 实现」、测试接缝与验证计数（lib 47 / conpty 5）→ 按最终 `session_manager.rs`（`ResizeDrainSource` / `drain_before_resize` 双预算 + 出口复检 + helper/顺序用例）与 `async_adapter.rs` 排空能力同步

## 结论

- 需修复项：0
- critical/high/medium/low：0 / 0 / 0 / 0
