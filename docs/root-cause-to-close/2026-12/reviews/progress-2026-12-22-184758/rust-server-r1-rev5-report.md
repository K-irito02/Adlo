## 范围

- scope：rust-server
- phase：r1
- rev：5
- 覆盖：`adlo/crates/server/Cargo.toml`、`examples/terminal_perf_bench.rs`、`src/engine.rs`、`src/lib.rs`、`src/pty_ws.rs`、`src/state.rs`、`src/terminal_engine.rs`、`src/test_util.rs`、`tests/pty_ws.rs`（只读 `.review-diffs/*-r1-rev5.diff` 快照与当前工作区源码；对照 rev4 报告与进度文件；未运行测试套件，未启动任何 dev server/端口）。
- rev5 增量：逐文件哈希核对 rev4/rev5 快照，9 个文件中仅 `src/terminal_engine.rs` 变化（新增 199ms 段第二个 `Search` 屏障及其注释），其余 8 个文件逐字节相同。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1（low，199ms 断言未形成屏障）：已关闭。`terminal_engine.rs:2199-2224` 在 199ms 批次后补发第二个 `Search` 并分别 `recv_until_json` 取 `boundary_before` / `boundary_after`，对两段消息合并断言无 `Binary` 与 `scrollbar`。主循环同批次先发 `responses`（`terminal_engine.rs:1126-1128`，含第一条 `search` 回执）再发渲染帧（`:1150-1164`）与 `scrollbar`（`:1166-1184`），因此若 `HIDDEN_MIN_FRAME_INTERVAL ≤ 199ms`，199ms 批次误发的帧/scrollbar 会排在第二条回执之前并被 `boundary_after` 捕获，用例变红；窗口值 200ms 时 199ms 批次 `may_send_frame` / `scrollbar_may_send` 均为假、断言通过，210ms 批次继续覆盖到期补发（`LINE_29` 帧 + 新 scrollbar）。删除性推演成立：将 `HIDDEN_MIN_FRAME_INTERVAL` 改为 100ms 或 199ms，`boundary_after` 必含 `Binary`/`scrollbar` 而 panic。
- 上轮其余已关闭项保持关闭：`tests/pty_ws.rs:342-368` 隐藏→可见集成用例仍无墙钟窗口断言（仅验证恢复可见后收到 `HIDDEN_MARKER`）；`terminal_engine.rs:4` 模块文档仍指向 `pty_ws.rs::dispatch_frame` 与本模块各文本帧发送分支；`engine_encodes_cell_mouse_with_scaled_fractional_geometry`（`terminal_engine.rs:2372`）与 `parses_win32_key_metadata_from_ws_frame`（`pty_ws.rs:668`）仍存在且未受本轮改动影响。

## 新增发现

- 无。rev5 仅改动可控时钟单测的 199ms 屏障段，未触碰生产代码，无新增回归；新增注释（`terminal_engine.rs:2198,2204`）与消息发送顺序及断言行为逐句相符，无绝对断言漂移。

## 记录不修

- 跨 scope 已知（P4 不扩产品行为）：`adlo/frontend/src/app/features/terminal/terminalInput.ts` 的 `keyboardEventToPtyKey` 不产生 `win32` 字段，服务端 win32 解析/编码当前仅自定义 WS 客户端与单测可达；留 frontend-terminal-view 跟踪。
- Duplicated Code（可选整理）：`pty_ws.rs:608-614` 的 `error_message` 与 `terminal_engine.rs:330-336` 的 `error_json` 重复构造 `kind=error` JSON；不影响行为，可后续合并。
- 文档/ADR/GLOSSARY 同步（P5）：`docs/**`、ADR 0057/0058/0059、GLOSSARY 等不在 P4 代码审查范围，留 P5 核对。
- 审查方式：未运行测试套件，未启动 dev server/浏览器，无端口占用；测试有效性判断均为读实现 + 删除性推演。

## 结论

- 需修复项：0
- critical/high/medium/low：0/0/0/0
