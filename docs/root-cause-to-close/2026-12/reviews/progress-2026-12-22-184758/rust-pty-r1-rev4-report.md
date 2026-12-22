## 范围

- scope：rust-pty
- phase：r1
- rev：4
- 审查文件：`adlo/crates/pty/src/coalesce.rs`、`adlo/crates/pty/src/session_manager.rs`、`adlo/crates/pty/src/shell_resolver.rs`
- 快照：`.review-diffs/adlo_crates_pty_src_coalesce.rs-r1-rev4.diff`、`.review-diffs/adlo_crates_pty_src_session_manager.rs-r1-rev4.diff`、`.review-diffs/adlo_crates_pty_src_shell_resolver.rs-r1-rev4.diff`；对照上轮报告 `.review-diffs/rust-pty-r1-rev3-report.md`、`manifest-r1-rev4.md`、`claims-r1-rev4.md`、`tests-ack-r1-rev4.md`、`docs/root-cause-to-close/2026-12/progress-2026-12-22-184758.md`
- 上下文核对（只读）：`adlo/crates/pty/src/lib.rs`、`adlo/crates/pty/src/rust_pty_impl.rs`、`adlo/crates/server/src/terminal_engine.rs`（`Effect::PwdChanged` 消费与 `engine_converts_pwd_bell_and_color_query_replies`）、`adlo/crates/ghostty-vt/src/bindings.rs`（OSC 7/9/1337 pwd 回调文档）、`adlo/frontend/src/app/features/terminal/terminalPtyRuntime.ts`（`pwd` 事件消费）
- `claims-r1-rev4.md` 中无 `adlo/crates/pty/**` 条目（仅 vendored libghostty-vt 头文件）；`tests-ack-r1-rev4.md` 仅列 JS/TS 用例，Rust 新用例按删除性推演核对
- 未运行测试套件、未启动 dev server、未占用端口；测试有效性按删除性推演判断。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1（medium，原始字节透传回归覆盖）：**已关闭**。新增私有 `PtySession` 会话面（`session_manager.rs:45-106`），生产实现 `RustPtySessionImpl` 逐方法转发（`id/shell/cwd/status/size/master_handle/take_command_rx/read/write/resize/kill` 签名与 `rust_pty_impl.rs:156-220` 一致），`create` 在非测试构建下仍走 `spawn_session` → `Arc<dyn PtySession>`，行为与旧实现一致；`PtySessionHandle.session` 收窄为私有且全仓仅本文件使用（grep 仅 `session_manager.rs` 命中），无跨 crate 破坏。测试 `create_reader_forwards_raw_chunks_without_lossy_conversion`（`session_manager.rs:533-560`）从公共入口 `AsyncSessionManager::create` 进入，通过 `#[cfg(test)] with_test_session` 注入 `FakePtySession` 分两 chunk 输出 `[0xff,0xfe,0x80,0xe4,0xb8]` 与 `[0xad]`，真实经过 reader task 的 `read` → `forward_raw_output`（`250-251`）→ 尾批 flush（`321-322`）→ `emitter.emit_output`，断言 emitter 收到的字节逐字节相等。删除性推演：把 `250` 的 `&buf[..n]` 恢复为 `String::from_utf8_lossy(&buf[..n]).as_bytes()`（或恢复旧 carry + lossy 循环再转字节），非法字节 `0xff/0xfe/0x80` 变为 `EF BF BD`，`549-552` 的 `assert_eq!` 变红；把 `forward_raw_output` 或 `OutputCoalescer` 改回 lossy/String 同样变红（`coalesce.rs:140-147` 已锁 `push/take` 原字节）。失效文案已同步：`coalesce.rs:142` 改为「跨 push 边界拆分的『中』」，`session_manager.rs:534` 用例名与断言一致（真实 read 分块）。
- F2（low，`shell_resolver.rs` OSC 9;9 安全说明旧 xterm 论证）：**已关闭**。`shell_resolver.rs:312-314` 已改为当前引擎依据：libghostty-vt 将 OSC 9;9 解析为目录上报回调（`Effect::PwdChanged`），不把序列写入屏幕，前端消费 pwd 事件更新标签目录。与 `ghostty-vt/src/bindings.rs:2984,3067-3068`（OSC 7/9/1337 触发 pwd_changed 回调）及 `terminal_engine.rs:1193`（`Effect::PwdChanged(cwd) => EngineEvent::Pwd(cwd)`）、`1718-1727` 测试、`terminalPtyRuntime.ts:162-163`（`event.kind === 'pwd'` → `recordReportedCwd`）一致；全仓 `adlo/crates/pty` 已无 `xterm` 残留。

## 新增发现

- 无。rev4 变更仅包含上述 `PtySession` 抽象、公共入口回归用例与 `shell_resolver` 注释更新，未发现新引入的正确性、副作用、死代码或注释漂移问题；`session_manager.rs:45`、`320-326` 等相邻注释与实现一致。

## 记录不修

- `RecordingEmitter.terminated`：上轮记为仅写不读的测试脚手架可选清理；rev4 用例已在 `session_manager.rs:543` 轮询读取该字段，现已不属写而不读，保留记录不单列。
- `coalesce.rs:17` `DEFAULT_MAX_BYTES` 文案「单帧目标上限」为基底既有措辞（不在本轮修改行），非绝对上界承诺；沿用上轮记录不修。
- ADR 0052 中「≤32 KiB / ≤8 ms」的同类措辞留给 P5 用 `domain-modeling` 同步（文档不属 P4 主表）。
- `adlo/crates/server/src/terminal_engine.rs:29`「与旧 xterm 池默认配置保持一致」为历史基线说明，留 rust-server 判断/P5 核对，不在本 scope 主表重复。

## 结论

- 需修复项：0
- critical/high/medium/low：0 / 0 / 0 / 0
