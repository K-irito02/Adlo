## 范围

- scope：rust
- phase：r1
- rev：2
- 归属文件（5）：`adlo/crates/ghostty-vt/src/lib.rs`、`adlo/crates/ghostty-vt/src/render.rs`、`adlo/crates/ghostty-vt/src/terminal.rs`、`adlo/crates/ghostty-vt/tests/engine_contract.rs`、`adlo/crates/server/src/terminal_engine.rs`
- 需求真源：`docs/root-cause-to-close/2026-12/progress-2026-12-23-223416.md` 事项 1（cursor-only 帧 / win32 门控 / DEC 2026 同步输出）与事项 8（OSC 22 鼠标形状）。
- 只读审查 rev2 完整快照 diff 与工作区源码；未运行测试、未运行 git 命令、未改源码。
- Spec 轴复核：对照需求真源，Rust 侧五项行为（`Dirty::False` 纯光标可见性帧、`?9001h` 门控 win32 编码、`?2026h/l` 同步输出暂缓与 150ms 兜底、OSC 22 `mouse_shape` 读取、`mouseShape` 控制事件）均有实现、导出与行为用例，无需求缺失、无范围蔓延、无实现错位。
- Standards 轴复核：新增导出均带领域/消费方文档且有真实跨 crate 消费方（`adl-server` 的 `terminal_engine`），无测试专用 `pub` 包装；新增/修改注释与最终实现逐句相符，未使用绝对化断言措辞；测试均从公共入口或既有内部入口断言行为，删除对应修复会变红。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1（low）：已关闭。`adlo/crates/server/src/terminal_engine.rs:4-5` 已改为指向 `pty_ws.rs::dispatch_frame` 与本模块发送分支（如 EngineEvent、search 回执与主循环事件），不再逐一枚举漏项；第 5 行补充 `WIRE_RENDER_FRAME` 含「仅光标/可见性变化的 `dirty=0` 空行部分帧」。与实现核对：主循环 `mouseShape` 事件（`terminal_engine.rs:1234-1246`）属于「主循环事件」，`render_wire_frame` 在 `Dirty::False` 且 cursor 变化时输出 `full=false`、`dirty=0`、0 行的部分帧（`terminal_engine.rs:796-817`），注释与实现一致。
- F2（low）：已关闭。`adlo/crates/ghostty-vt/src/render.rs:171-173` 为 `RenderState::cursor` 补齐文档，写明供 `adl-server` 的 `terminal_engine::render_wire_frame` 在 `Dirty::False` 时判断是否仅光标变化并发送 cursor-only 部分帧，与 `terminal_engine.rs:796-801` 调用一致；`adlo/crates/ghostty-vt/src/terminal.rs:18-19` 为 `MouseShape` 补齐领域（OSC 22 / W3C 指针形状，对应 `GhosttyMouseShape`）与消费方（`terminal_engine` 轮询转发 `mouseShape` 控制事件）；`terminal.rs:354-356` 为 `Terminal::mouse_shape` 写明消费方与「状态变化时发 `mouseShape` 事件」，与 `terminal_engine.rs:1234-1246` 一致。新增 `pub` 导出均有真实跨 crate 消费方，无测试专用包装。

## 新增发现

- 无。

## 记录不修

- rev1 已记录的 `OSC 22 初始 Text` 与显式 `OSC 22;text` 不可区分（上游 API 限制）、`reset()` 未清空 `last_cursor`/`last_mouse_shape` 但由 `pending_force_full` 与全量帧刷新覆盖，本轮无变化，维持原记录。
- 进度文件中 `reset/rekey 清空 last_cursor` 的表述与源码（仅 `rekey()` 清空、`reset()` 依靠 force_full 覆盖）存在文档漂移，属 `docs/**` 范围，留 P5 同步，不作为本轮代码需修复项。

## 结论

- 需修复项：0
- critical/high/medium/low：0 / 0 / 0 / 0
