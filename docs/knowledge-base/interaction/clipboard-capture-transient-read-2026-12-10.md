# 剪贴板捕获：收到 WM_CLIPBOARDUPDATE 却瞬时读到空（2026-12-10）

来源：`docs/root-cause-to-close/2026-12/progress-2026-12-10-161241.md`（P0–P4）。
相关实现：`adlo/crates/clipboard/src/monitor.rs`、`read.rs`、`tests/clipboard_capture.rs`。

## 1. 现象与根因

用户复制后剪贴板历史**偶发**不新增条目；服务端日志有 `change received`，但既无入库记录也无报错。

根因不是「剪贴板真的空」，而是**通知瞬间读通道瞬时失败**：

- `WM_CLIPBOARDUPDATE` 到达后立即调用 `GetClipboardData(CF_UNICODETEXT)`，在部分时序下返回
  NULL，`GetLastError()` 为 **1418「线程没有打开的剪贴板」**（`ERROR_CLIPBOARD_NOT_OPEN`）。
- 同一时刻主线程直接读同一份剪贴板却成功；`is_format_avail()` 仍返回 true，说明格式已存在。
- `read_current` 把各格式 `read_clipboard(...).is_ok()` 的失败一律折叠为 `None`，于是
  `handle_change` 的 `Ok(None) => {}` 静默丢弃：不重试、不留痕。

实测（外部 `clip.exe` 连续复制 40 次、间隔 0.8s）：修复前测试进程内 **0/40 入库**、
5/5 通知全部落到 `Ok(None)`；通知后延迟 50ms 重读即恢复，修复后 **40/40**。

## 2. 修复接线

- **延迟重读**：一次通知最多 5 次读取（首次 + 4 次重试），退避 50/100/200/400ms、总计约 750ms；
  仍为空才判「真空」。真正的 `Err`（读取/入库错误）只告警一次、不重试。
- **一致性判据**：用 `clipboard_win::raw::seq_num()`（`GetClipboardSequenceNumber`）在通知时采样；
  首读成功但序号在通知与读取之间变化，说明内容已被下一次复制覆盖——**只跳过本次广播**。
  注意：`read_current` 返回前已 `insert_or_bump` 入库，判据在入库之后，**不要**把它前移到入库前
  「阻止旧内容入库」，否则会真的丢掉通知时刻确实在剪贴板上的内容。
- **可诊断**：空读记 `debug!(attempt, will_retry)`，耗尽记 `debug!(attempts, seq)`；真错误记 `warn!`。

## 3. 可复用方法

1. **先区分「读取失败」与「内容为空」**：Getter 返回 `Err` 时不要用 `.is_ok()` 折叠成空值，
   否则根因会被静默吞掉。脱敏后的诊断可临时打印格式可用性与原始错误码。
2. **同进程对照取证**：通知线程读失败、主线程同刻读成功，能快速排除「剪贴板真空」与
   「其他进程锁死通道」。
3. **注入式接缝**：把读取 / 睡眠 / 序号查询做成参数，用假实现锁住「空读重试、耗尽、错误不重试、
   首读判旧、重试不判旧」五条分支，无需真实剪贴板。
4. **端到端用例**：`clip.exe` ×N 断言入库数 == N（`#[ignore]` 手工触发，避免污染日常测试与用户剪贴板）；
   运行 `pnpm --dir adlo run test:clipboard-e2e`。复制间隔要大于一次通知的最大重试窗口，避免重读跨进下一次复制。
5. **别混淆干扰项**：WebView2 剪贴板权限对话框会锁住读取通道，表现为「完全收不到内容」，
   与本条的「收到通知但瞬时读失败」不是同一回事；排查前先清掉该对话框。
