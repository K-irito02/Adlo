## 范围

- scope：rust
- phase：r2
- rev：2
- 归属文件（5）：`adlo/crates/ghostty-vt/src/lib.rs`、`adlo/crates/ghostty-vt/src/render.rs`、`adlo/crates/ghostty-vt/src/terminal.rs`、`adlo/crates/ghostty-vt/tests/engine_contract.rs`、`adlo/crates/server/src/terminal_engine.rs`
- 只读审查 r2 rev2 完整快照 diff 与当前源码；未运行测试、未运行 git 命令、未改源码/配置/测试。
- 本轮增量：其余 4 个 rust 文件 r2 rev2 diff 与 r2 rev1 字节相同（SHA256 一致），唯一变化为 `terminal.rs` 删除 `get_bool` 上的 `#[allow(dead_code)]`。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1（low，`terminal.rs` 私有方法 `get_bool` 的 `#[allow(dead_code)]` 失效）— 已关闭：当前 `terminal.rs:336` 为 `fn get_bool(&self, data: bindings::TerminalData::Type) -> Result<bool>`，其上一行已无 `#[allow(dead_code)]`；`get_bool` 唯一调用点为 `terminal.rs:350`（`mouse_tracking`），`mouse_tracking` 由 `terminal_engine.rs:782` 真实消费，删除该属性后方法仍被可达路径使用，不触发 dead_code 告警。r2 rev2 `terminal.rs` diff 仅在 `@@ -210,7 +333,6 @@` hunk 删除该属性行，未改方法体或相邻注释。

## 新增发现

- 无。

## 记录不修

- 沿用 r2 rev1 记录：`terminal_engine.rs` 测试助手 `decode_frame_cursor` / `decode_frame_rows` 各自内联解析闭包重复，属测试可读性辅助，可选合并；`terminal_engine.rs` 中 `Text`/`Key`/`Paste` 三分支重复 `has_output && scroll_to_bottom_on_user_input()` 为预存逻辑，可选提取；`SCROLLBACK_LINES` 注释仅说明数值来源；进度文件中 `reset/rekey 清空 last_cursor` 表述漂移属 `docs/**`，留 P5。均不进入主表。

## 结论

- 需修复项：0
- critical/high/medium/low：0 / 0 / 0 / 0
