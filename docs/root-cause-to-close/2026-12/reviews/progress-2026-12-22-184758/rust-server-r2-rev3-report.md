## 范围

- scope：rust-server
- phase：r2
- rev：3
- 覆盖：`adlo/crates/server/Cargo.toml`、`examples/terminal_perf_bench.rs`、`src/engine.rs`、`src/lib.rs`、`src/pty_ws.rs`、`src/state.rs`、`src/terminal_engine.rs`、`src/test_util.rs`、`tests/pty_ws.rs`（对照 `.review-diffs/*-r2-rev3.diff` 快照与上一轮报告逐条核验 F1–F2，并检查本轮修复引入的回归与失效注释）。
- 本轮 rust-server 归属文件仅有 `adlo/crates/server/src/terminal_engine.rs` 发生变化：`search_with` 的 `Err` 分支两行由 `"kind": "search"` + `"matches": []` 改为 `"kind": "error"` + `"message": message`（`-r2-rev2.diff` 与 `-r2-rev3.diff` 逐行比对确认其余 8 个归属文件逐字节相同）。跨 scope 的 `pty-ws.ts` 仅注释行删去 `` `text` ``（归属 frontend-ipc-bridge）。未运行测试套件，未启动 dev server/端口。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1（medium，`search_with` 错误分支把错误帧 kind 改为 `search`）：已关闭。`terminal_engine.rs:679-683` 的 `Err` 分支现直接构造 `json!({ "kind": "error", "sessionId": session_id, "message": message })`，不再有 `error_json` 字符串→`Value` 往返，也不再输出前端 `search` 分支不消费的 `matches: []`（`pty-ws.ts:315-329` 对 `search` 帧只发搜索事件、不读 `message`）。错误帧恢复为与 `error_json`（`terminal_engine.rs:333-339`）及其余命令失败分支一致的 `kind:"error"` 契约，前端 `pty-ws.ts:338-358` 的 `case 'error'` 会读取 `frame.message`、调用 `diagnosticsHook?.onErrorFrame(message)` 并按 `sessionId` 归因。删除性推演：若把该行改回 `"kind": "search"`，搜索失败帧将落回 `case 'search'`，`message` 丢失且 `onErrorFrame` 不触发，与其余失败路径不一致（当前无自动用例直接覆盖 search 失败帧，此为该路径既有测试缺口，不在本轮修复范围）。
- F2（low，`pty-ws.ts` 协议注释残留 `` `text` ``）：已关闭。`adlo/frontend/src/shared/ipc/pty-ws.ts:22-25` 当前列表为 `create` / `input` / `key` / `mouse` / ...，`text` 已删除；`-r2-rev3.diff` 的该行同步为 `create` / `input` /，与 `pty_ws.rs` 的 `dispatch_frame` 只处理 `"input"` 一致。

## 新增发现

- 无。本轮 rust-server 唯一改动是 `search_with` 的 `Err` 分支（切回 `kind:"error"` 并去掉多余的 `matches: []`），未引入新的函数/字段/注释，未发现回归、失效注释或新死代码；`error_json` 仍被其余 13 处失败路径使用，无未使用警告理由。

## 记录不修

- Duplicated Code（可选整理）：`terminal_engine.rs:679-683` 的内联 `json!` 与 `terminal_engine.rs:333-339` 的 `error_json` 仍重复构造 `kind=error` 形状，功能与契约一致，可选让 `error_json` 返回 `Value` 后共用。
- 示例基准整洁（可选）：`examples/terminal_perf_bench.rs` 的 `(index, ms)` 元组只读 `ms`，不影响结果与契约。
- 用例标题措辞（可选，非失效断言）：`tests/pty_ws.rs` 的 `pty_ws_text_and_key_enter_close_the_input_loop` 与 `.expect("send text")` 仍用“text”指代文本内容（实际通过 `kind:"input"` + `data` 发送），标题承诺行为仍被断言覆盖。
- 协议命令保留（非死代码）：`selection`、`reset`、`rekey` 由迁移规格与工单 04 要求保留其后端能力，测试覆盖它们。
- session-key 生命周期核对：本轮未新增/修改任何按 session/key 分桶的容器；`TerminalEngineManager.sessions` 在 `kill` 与线程退出路径清理，未发现本轮引入的残留。
- 文档/ADR/GLOSSARY/进度文件同步（P5）：`docs/**`、ADR、GLOSSARY、进度文件事实漂移不在 P4 代码审查范围，留 P5 核对。

## 结论

- 需修复项：0
- critical/high/medium/low：0/0/0/0

<!-- 返回前运行：pnpm --dir adlo run review:report -- check <本文件>（退出码 0 才算完成） -->
