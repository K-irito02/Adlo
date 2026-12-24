## 范围

- scope：terminal-cursor
- phase：r2
- rev：1
- 审查文件：`adlo/crates/server/src/terminal_engine.rs`（快照 `adlo_crates_server_src_terminal_engine.rs-r2-rev1.diff`）
- 需求真源：`docs/root-cause-to-close/2026-12/progress-2026-12-24-215944.md` 事项 1（OpenCode TUI 鼠标移入变 I-beam）
- R2 清理审查结论：本轮 diff 与 R1 rev1 相同（新增 `mouse_shape_announced` / `replay_control_state` 两个线程本地标量、`SetHidden(false)` 重放分支与两条引擎线程事件流测试）。逐项核对死代码、冗余守卫、根因修复后多余防御、应删/降级日志、无用变量/分支、测试过重或空转：
  - 日志：本 diff 未新增或改动任何 `tracing` / 诊断日志。
  - 变量/分支：`mouse_shape_announced`、`replay_control_state`、`changed` 均有实际读取点，无未使用变量；`Reset`/`Rekey` 未重置这两个标量不影响正确性（`last_mouse_shape` 同样未重置，重放/变化判定保持一致）。
  - 守卫：`1245` 行 `if shape != MouseShape::Text || mouse_shape_announced` 在 `changed` 分支内恒真（证明见「记录不修」），属 R1 已记录的可选简化，不改变行为，维持记录不修；`1256` 行 `else if replay_control_state && mouse_shape_announced` 中的 `mouse_shape_announced` 是普通 shell 隐式 `Text` 不被重放的真实保护，非多余防御。
  - 测试：新增两条测试均从 `run_engine_thread` 公共事件流进入，有会变红的实质断言；`saw_*` 三个辅助函数仅被这两条测试消费，无空转/无断言用例；等待采用既有 5s `recv_timeout` + Search 屏障模式，无固定 sleep 或过重负载。
  - 未运行测试套件、未启动服务器/端口、未执行 git 命令。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- 无上一轮 finding。

## 新增发现

- 无。

## 记录不修

- `adlo/crates/server/src/terminal_engine.rs:1245`：`changed` 分支内 `if shape != MouseShape::Text || mouse_shape_announced` 恒真（`last_mouse_shape` 初值 `Text` 且仅在 `changed` 分支内赋值；`shape == Text` 且 `changed` 时此前必已由非 `Text` 形状置 `mouse_shape_announced = true`）。R1 已记录为可选简化，保留不改变行为且可读作不变量自文档；真正排除普通 shell 隐式 `Text` 重放的是 `1256` 行的 `mouse_shape_announced` 条件，无需修复。
- 两条新增测试与既有 `emits_mouse_shape_control_event_from_osc22` 重复了引擎线程/`RecordingSink`/Search 屏障的初始化样板，属本文件既有测试写法，可后续统一提取 helper，纯风格不列需修复。

## 结论

- 需修复项：0
- critical/high/medium/low：各 0
