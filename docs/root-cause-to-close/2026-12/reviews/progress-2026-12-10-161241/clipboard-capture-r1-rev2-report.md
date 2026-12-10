## 范围

- scope：clipboard-capture
- phase：r1
- rev：2
- owned 文件：`adlo/crates/clipboard/src/monitor.rs`、`adlo/crates/clipboard/src/read.rs`、`adlo/crates/clipboard/tests/clipboard_capture.rs`（其他文件只读上下文）
- 本轮未执行任何测试/门禁；仅读 rev2 快照、rev1 快照与工作区源码，测试有效性用删除性推演判定。未启动 dev server / 浏览器，未占用端口。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- **F1（medium）已关闭。**
  - 退避表改为 `READ_RETRY_DELAYS: [u64; 4] = [50, 100, 200, 400]`（`monitor.rs:103-105`）；循环 `for attempt in 0..=READ_RETRY_DELAYS.len()`（`monitor.rs:125`）即 `0..=4`、共 5 次读取；`attempt > 0` 时取 `READ_RETRY_DELAYS[attempt - 1]`（最大下标 3，等于数组上界，无越界），睡眠精确为 50/100/200/400ms、合计 750ms。
  - `monitor.rs:103-104` 的注释「首次读取 + 最多 4 次重试（共 5 次读取）」「首次不等待，其余四次读取前依次睡眠 50 / 100 / 200 / 400ms，总退避约 750ms」与实现逐句相符；旧的「总计最多约 1.55s」及 800ms 零消费项已不存在（grep 全仓无 `1.55`/`1550`/`READ_RETRY_DELAYS` 相关残留）。
  - `exhausts_retries_and_treats_as_empty`（`monitor.rs:312-338`）现断言 `calls == READ_RETRY_DELAYS.len() + 1`（=5）且 `sleeps == [50,100,200,400]` 精确序列。删除性推演：把循环改回 `0..len`（4 次读取）→ `calls` 与 `sleeps` 双双变红；表增/减一项 → 长度或序列不符变红。F1 指出的「第 5 段无守卫」已消除。
  - `monitor.rs:158-162` 的耗尽日志 `attempts = READ_RETRY_DELAYS.len() + 1`（=5）与读取次数一致，不再出现旧版 `len()` 与实际次数错位。
  - E2E `STEP_MS` 700→800（`tests/clipboard_capture.rs:36`）并补注释「大于一次通知的最大重试窗口（约 750ms）」，800 > 750，rev1 指出的「700 < 实际 750」已修正。
- **F2（low）已关闭。**
  - 模块文档改为「并用剪贴板序号做一致性判据：首读成功但序号在通知与读取之间变化时只跳过本次广播（条目已入库，内容当时确实在剪贴板上），避免把已被下一次复制取代的旧 id 当作当前条目广播」（`monitor.rs:11-12`），与 `read.rs:149-156`（先 `insert_or_bump` 再返回 `Ok(Some(...))`）和 `monitor.rs:134-145`（判据只 `return None`、不触库、不广播）逐句相符；旧表述「避免把…旧内容当成新条目」已删除。
  - `attempt == 0` 限定与紧随其后的内层注释（`monitor.rs:131-133`）一致；`retry_path_keeps_current_item_even_if_sequence_advanced` 仍锁住该限定（去掉 `attempt == 0` 后该用例会返回 `None` 变红），`skips_stale_item_when_sequence_changed_during_read` 锁住「判旧即不广播」。

## 新增发现

- 无。rev2 的改动面（monitor.rs 退避表/循环/注释、tests STEP_MS、模块文档措辞）逐项核对，未引入行为回归或契约错误：
  - 5 次读取的下标关系正确；`READ_RETRY_DELAYS[attempt - 1]` 最大 3，不会越界；`attempt + 1` 日志计数 5 与耗尽日志 5 一致。
  - 序号判据仍在入库之后执行，语义未变；`None` 路径依旧只跳过本次广播，不影响已入库条目。
  - `read.rs` 本轮快照与 rev1 快照逐行一致（无实质改动）；`current_seq()` 使用 `clipboard_win::raw::seq_num() -> Option<NonZeroU32>`（crate 5.4.1），`.map(|n| n.get())` 得到 `Option<u32>`，与 `handle_change` 的 `seq_at_notify: Option<u32>` / `Q: Fn() -> Option<u32>` 及测试注入点签名匹配；`seq_num` 返回 0 时为 `None`，与「序号不可用则跳过判据」注释相符。
  - 注释中的绝对断言（「共 5 次读取」「总退避约 750ms」「条目已入库」）均可由代码/测试证明，无过度承诺。

## 记录不修

- E2E `STEP_MS = 800` 距 750ms 退避窗口仅约 50ms 余量（读取 + `insert_or_bump` 耗时未计入）；文本读取为毫秒级且进度文件记录 40/40 通过，未观察到 flake。若后续出现偶发，可提到 1000ms+ —— 可选加强，不改变当前事实。
- `monitor.rs:149` 末次（第 5 次）空读仍记 `debug!(attempt = 5, "empty read, retrying")`，实际不再重试；紧随的 exhausted 日志已说明，纯日志措辞，无行为影响。
- `read_after_notification` 函数文档「若读取期间序号又变了…」（`monitor.rs:110-111`）未复述「仅首读路径」限定；紧随其后的内层注释与模块文档已明确该限定，属措辞收敛项。
- 预存项（rev1 已记录，未因本轮改动变化）：E2E panic 时不清理临时 DB/目录、`ClipboardMonitorHandle` Drop 走阻塞 `recv`；`read.rs` 的 `Ok(None)` 未用枚举区分真空/瞬态/无格式；E2E 用 `count == n` 而不逐条校验文本。均为可选/记录项。
- `docs/**`（进度文件的 750ms 口径）由 P5 统一同步；本轮代码注释与进度文件口径已一致。

## 结论

- 需修复项：0
- critical/high/medium/low：0 / 0 / 0 / 0
