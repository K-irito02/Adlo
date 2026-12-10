## 范围

- scope：clipboard-capture
- phase：r2
- rev：2
- 文件（owner）：
  - `adlo/crates/clipboard/src/monitor.rs`
  - `adlo/crates/clipboard/src/read.rs`
  - `adlo/crates/clipboard/tests/clipboard_capture.rs`
- 本轮只做复审：确认上一轮主表 finding 是否关闭，并检查该修复是否引入回归；不重新判定已关闭的 R1 正确性，不重复已记录的清理项。
- 只读审查：未改源码、未跑门禁/测试（单测由主代理执行，37 passed）、未启动服务，未占用端口。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- R2 rev1 F1（low，日志：最后一次空读仍打印 "empty read, retrying"，与随后结束的循环不符）→ **已关闭**。
  - 文案改为中性：`tracing::debug!(attempt = attempt + 1, will_retry, "clipboard monitor: empty read")`（monitor.rs:152），不再承诺重试。
  - 新增布尔字段 `will_retry = attempt < READ_RETRY_DELAYS.len()`（monitor.rs:151）。循环为 `0..=READ_RETRY_DELAYS.len()`（monitor.rs:125），`READ_RETRY_DELAYS.len() == 4`（monitor.rs:105），故 attempt=0..=3 记 `true`、最后一次 attempt=4 记 `false`，与「第 5 次读完即退出」一致；字段值可直接由 `exhausts_retries_and_treats_as_empty` 断言的总读取次数（`READ_RETRY_DELAYS.len() + 1 == 5`，monitor.rs:182）推出，无矛盾。
  - 相邻注释（monitor.rs:149-150）与实现逐句相符：说明「最后一次空读后循环随即结束」及 `will_retry` 的用途，未残留「retrying」承诺。
  - 修复仅触及日志文本与字段，未改控制流、返回值或广播语义。
- 上一轮（R2 rev1）主表仅此 1 条；R1 四条「有据保留」项与 rev1 报告「记录不修」各项不在本轮范围，未重复判定，本轮也未发现其被本次修复掩盖或改变。

## 新增发现

- 无。回归核对：
  - 与 r2-rev1 快照相比，本 scope 仅 `monitor.rs` 的 `Ok(None)` 分支有差异（新增 2 行注释、`will_retry` 字段、中性文案）；`read.rs` 与 `tests/clipboard_capture.rs` 的 rev2 快照与 rev1 逐字节一致（SHA256 相同），无附带改动。
  - `tracing` 字段语法为既有仓库用法（`attempt = expr` 与 `will_retry` 布尔简写），主代理 37 个单测通过亦佐证可编译；日志字段无消费方依赖，不存在对外契约回归。
  - 不涉及持久化、`await` 状态重读、session-keyed 容器或 IPC 契约，无对应专项风险。

## 结论

- 需修复项：0
- critical/high/medium/low：0 / 0 / 0 / 0

## 记录不修

- `monitor.rs:152` 与 `monitor.rs:161-165`：最后一次空读会依次打印 `empty read`（`will_retry=false`）与 `read exhausted`，两条同层 debug 相邻略重复；信息正确且便于定位，属可接受冗余。
- 延续 rev1 已记录项（不重复展开）：`read.rs:64` 全路径 `raw::seq_num()` 风格不一致、`monitor.rs:222` tests 内 `use std::time::Duration` 与 `use super::*` 冗余、`tests/clipboard_capture.rs` `store` 存活导致临时清理 no-op、`monitor.rs:181` 注释措辞 nit。均不影响行为，留待后续统一清理。
