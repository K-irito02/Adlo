## 范围

- scope：terminal-cursor
- phase：r1
- rev：1
- 审查文件：`adlo/crates/server/src/terminal_engine.rs`（快照 `adlo_crates_server_src_terminal_engine.rs-r1-rev1.diff`）
- 需求真源：`docs/root-cause-to-close/2026-12/progress-2026-12-24-215944.md` 事项 1（OpenCode TUI 鼠标移入变 I-beam）
- 双轴结论：
  - Spec：需求「重挂/重新可见时重放当前 scrollbar（mouseTracking）与已声明过的 OSC 22 mouseShape；普通 shell 隐式初始 Text 不作为应用请求广播；有回归测试」均有对应实现与行为用例，无缺失、无范围蔓延、无实现错位。复核前端 `TerminalView.tsx:1236-1269` 在挂载/恢复可见时调用 `setVisibility(false)`，且事件订阅 effect（1018-1019 行）先于可见性 effect（1237 行）注册，重放帧落在已订阅之后；`pty_ws.rs:379-385` 将 visibility 帧直接映射为 `SetHidden`。
  - Standards：明文规约、本仓专项与判断项无违规；新增状态仅线程本地标量，无新增 `pub`/容器/异步写盘/凭据/UI 路径；测试从引擎线程公共事件流进入，删除性推演见下。可选简化项记录在「记录不修」，不计为需修复。
- 测试有效性（删除性推演，未实跑测试）：
  - `replays_control_state_when_view_becomes_visible`：删掉 `SetHidden(false)` 赋予 `replay_control_state = true` 或删掉 scrollbar 条件的 `|| replay_control_state`，`replay` 中不再出现 `mouseTracking=true` 的 scrollbar，`visible replay must include current scrollbar mouseTracking state` 变红；删掉 mouseShape 的 `else if replay_control_state && mouse_shape_announced` 分支，`visible replay must include current OSC 22 mouse shape` 变红。
  - `visible_replay_does_not_announce_implicit_text_mouse_shape`：若把 replay 分支条件放宽为无条件 `replay_control_state`（去掉 `mouse_shape_announced`）或初始即广播隐式 Text，`!saw_any_mouse_shape(&replay)` / 首段断言变红。
  - 测试注释引用的 OpenCode 启动序列与 `adlo/crates/ghostty-vt/tests/fixtures/opencode_tui_stream.bin` 实测吻合（`1000h/1002h/1003h/1006h` 与 `]22;default` 均存在）。
- 未运行测试套件、未启动服务器/端口、未执行 git 命令。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- 无上一轮 finding。

## 新增发现

- 无。

## 记录不修

- `adlo/crates/server/src/terminal_engine.rs:1245`：`changed` 分支内的 `if shape != MouseShape::Text || mouse_shape_announced` 在本状态机下恒真（`last_mouse_shape` 初值为 `Text` 且仅在 `changed` 分支内更新，当 `changed && shape == Text` 时此前必已出现过非 `Text` 变化从而 `mouse_shape_announced == true`）；保留它不改变行为且可读作不变量自文档，仅在 `else if replay_control_state && mouse_shape_announced` 上的 `mouse_shape_announced` 承担普通 shell 保护作用。属可选简化，不列需修复。
- 首次显式 `OSC 22;text` 与 libghostty 隐式初始 `Text` 在 `mouse_shape()` 读取值上不可区分（上游 API 限制，2026-12-23 的 R1 已记录），本轮按需求只要求排除普通 shell 隐式 `Text` 被广播，不做额外解析，维持记录。
- `adlo/crates/ghostty-vt/src/terminal.rs:353-354` 的注释「状态变化时发 `mouseShape` 事件」未提及新增的重新可见重放；原描述仍成立（状态变化时确实发送），仅不完整而非与实现矛盾，可在后续改到该文件时顺手补一句。

## 结论

- 需修复项：0
- critical/high/medium/low：各 0
