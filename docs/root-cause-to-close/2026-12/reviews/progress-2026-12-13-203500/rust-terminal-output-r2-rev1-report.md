## 范围

- scope：rust-terminal-output ｜ phase：r2 ｜ rev：1
- 审查文件（manifest-r2-rev1 归属本 scope 的 5 个）：`adlo/crates/pty/src/coalesce.rs`、`adlo/crates/pty/src/lib.rs`、`adlo/crates/pty/src/session_manager.rs`、`adlo/crates/server/src/pty_ws.rs`、`adlo/crates/server/tests/pty_ws.rs`
- 本轮快照内容：5 个文件快照字节数与 R1 rev7 完全一致（6302 / 279 / 4683 / 7711 / 4449 B），抽查 diff 文本与 R1 rev5 报告描述的实现一致；即本 rev 无新改动，只做 R2 清理视角复核。
- R2 口径（本 scope 只看清理）：死代码、冗余守卫、根因修后多余的防御、应删/降级的诊断日志、仅为测试保留的生产分支。正当错误处理、系统边界校验、生产 `warn`/`error` 日志、纯风格不计。
- 取证方式：只读工作区源码（全文）+ 本轮快照 + 删除性推演；未运行测试套件、未启动 dev server、未占用端口、无后台进程残留。
- 上游决策对照：ADR-0052 的实现决定（尾批先于 `terminated`、连接收尾先 kill 再 join、出站 256 帧有界）本轮代码未动，仍一致；ADR / `docs/**` 措辞属 P5。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- 上一轮（`rust-terminal-output-r1-rev5-report.md`）无 finding，结论为零；本轮无「未关闭」项。
- R1 四个已关闭项的实现痕迹仍在，未被本轮改动掩盖：
  - F1（发送任务退出感知）：`pty_ws.rs:128` 的 `ended = &mut sender_task` 分支与 `:139-147` 收尾顺序仍在。
  - F2（`HARD_MAX_BYTES` 注释可证伪）：`coalesce.rs:26-27` 的「只约束配置取值、单批可越过一个块」仍在。
  - F3（新增 pub 面 / 仅测试方法）：`lib.rs:1` 仍是 `pub(crate) mod coalesce;`；全仓检索无 `is_due` / `OutputCoalescer::len` / `is_empty` 残留。
  - F4（合批接线无回归保护）：`tests/pty_ws.rs:129-200` 的四段断言仍在。

## 新增发现

- 无。按 R2 口径逐项核对（均无 finding）：
  1. **`coalesce.rs` 无仅为测试存在的 API**：`push` / `take` / `deadline()` 都有生产消费方（`session_manager.rs:173`、`:174`/`:187`/`:247`、`:112`）；`new(max_bytes, max_delay)` 经 `Default`（`coalesce.rs:77`）进入生产路径，测试复用同一构造器；`DEFAULT_MAX_BYTES` / `DEFAULT_MAX_DELAY` 供 `Default`（`:77`）、`HARD_MAX_BYTES` 供 `new` 的 `clamp`（`:40`）使用。模块为 `pub(crate)`，`pub` 项实际只到 crate 内，无跨 crate 暴露面；5 个文件均无 `#[allow(dead_code)]` / `#[cfg(test)]` 之外的分支。
  2. **`session_manager.rs` 的 `wait_for_flush` 不是多余抽象**（`:14-20`、`:112`、`:185`）：`tokio::select!` 需要一条始终 Pending 的分支来表达「当前无待落地内容」，`None => pending::<()>()` 正好给出「不就绪且不唤醒」的语义；若换成可选分支需在 select 之外再套判据，反而把「到期」与「无内容」两态混在一起。`deadline` 与 `pending` 严格同生同灭（`coalesce.rs:59-63` 只在 `pending.is_empty()` 时设、`:72-73` 与 `take` 同清），不存在「立即就绪但取不到内容」的空转。
  3. **三条 `break` 无冗余**：`Ok(0)`（`:116-119`）、读错误（`:179-182`）、命令通道关闭（`:237-240`）分别对应不同退出原因且各自带独立日志，循环外只有一份尾批（`:246-249`）与一次 `emit_terminated`（`:258`），没有「每个 break 各写一遍收尾」的重复。
  4. **`pty_ws.rs` 的 `is_finished()` 守卫是必需而非多余防御**（`:128`、`:145-147`）：`ended = &mut sender_task` 分支一旦触发，`JoinHandle` 的输出已被消费，再 `await` 同一句柄会进入非法二次轮询；守卫正是为这条半死连接收尾路径服务。正常关闭路径（Close / stream 结束）里发送任务通常仍在跑，`is_finished()` 为假，仍会真正 `await` 到结束。
  5. **`drop(emitter)` / `drop(tx)` 两个都不能省**（`:57`、`:142-143`）：`tx` 在 `:57` 被 clone 进 `WsEmitter`，`emitter` 内部持有另一份 `Sender`；漏掉任一份，`rx.recv()` 都不会返回 `None`，`sender_task.await` 会永久挂起。删除旧实现时也没有残留：`send_tx` / `send_rx` 与 `drop(send_tx)` 已全部消失，只剩一条队列。
  6. **诊断日志无新增噪音**：本轮唯一新增日志是 `emit_output` 队列关闭后的 `tracing::debug!`（`:42`，只在发送任务已结束、会话即将被 kill 的窗口内按批出现）与批次级 `trace!(frames, ...)`（`:78`、`:84`）；没有新增逐块 / 逐帧日志。
  7. **无仅为测试保留的生产分支**：生产代码中没有 `cfg(test)` 判定，`coalesce.rs` 的 `#[cfg(test)]` 只包住自己的 6 个单测。
  8. **`tests/pty_ws.rs` 新用例与既有用例不重复**：既有 5 条分别覆盖非法 JSON / 未知 kind / 未知 session / create 返回 id / echo 往返；新用例唯一覆盖「帧数 + 均值 + 洪峰后 sentinel + `terminated`」四段，且是唯一对合批接线有比例保护的断言。删除性推演：去掉 `session_manager.rs:173-177` 的接线，帧数回落到接近 8000 行、`frames < 1000` 与 `avg > 2048` 变红；去掉 `:247-249` 的尾批，`saw_tail_after_burst` 保持 false（`:198`）变红。共用部分只有 create/input 四行样板，属每条用例固有前置。

## 记录不修

- `session_manager.rs:108`「攒成 ≤32 KiB / ≤8 ms 的批」：`push` 是「整块追加后比较」（`coalesce.rs:55-63`），单批可越过 32 KiB 至多一个读块（`buf` 为 4 KiB，`session_manager.rs:102`），与 `coalesce.rs:26-27` 的「可越过该值一个块」自述略有张力；`≤8 ms` 是首块起算的攒批窗口，投递与背压等待另计。与 `coalesce.rs:9` / `:47` 同类措辞，R1 rev3 已判定不单独计项，本轮沿用（若要顺手改，可写「按 32 KiB / 8 ms 目标攒批，末块可越界一块」）。
- `session_manager.rs:105`、`:137` 的 `[ADL-DEBUG]` 编码探针：属基线（`a18b179`）既有代码，本 rev 只为过 `check-source-hygiene` 追加了 `hygiene-allow: encoding sample` 标记，探针本身每会话只打一条 `debug`。按技能约定 `[ADL-DEBUG]` 前缀在 P6 清零，本轮不重复开项；若不打算留到 P6，正确出口是删除探针或去掉 `[ADL-DEBUG]` 前缀改当常驻 debug，而不是长期挂 `hygiene-allow`。
- `session_manager.rs:173-177` 与 `:187` 的 `if let Some(out) = coalescer.take()`：`push` 返回 `true` 蕴含 `pending` 非空（`max_bytes` 已 `clamp(1, …)`），故该 `Option` 实际必为 `Some`；去掉守卫只能改用 `expect`，而读循环里引入 panic 路径比两行 Option 处理更差，判为有意保留的防御性写法，不计需修复。
- `coalesce.rs:111` `assert!(deadline <= Instant::now() + max_delay)` 恒真（`deadline` 由同一 `max_delay` 在 `now` 之前算出），`:90`「未到 8 ms」也没有对应时间断言——`push` 本身不读时钟。该用例仍能变红（`:110` 的 `expect` 与 `:114` 的「不重置计时」、`:116` 的清空断言对「首块不设 deadline / 后续块重置 / take 不清 deadline」三种变异都有效），故只作可选加强记录：可补 `deadline > Instant::now()`。
- `tests/pty_ws.rs:186` `Ok(Some(Ok(_))) => continue` 位于循环体末尾，`continue` 可省；`:138` 的 `#[ignore]` 原因串与 `:103` / `:113` 三处重复，可提为常量。均为纯风格 / 可选优化。
- `OUTBOUND_CAPACITY`（`pty_ws.rs:12-17`）的「≈125 帧/秒、256 帧≈2 秒」与 `:130`「半死连接不会发 close」的量化/措辞前提，R1 rev1 已记录并按 P5 文档校正处理，本轮不重复。
- 端口 / 进程：本轮只读源码，未启动 dev server、未跑测试，未占用任何端口，无后台进程残留。

## 结论

- 需修复项：0
- critical/high/medium/low：0 / 0 / 0 / 0
