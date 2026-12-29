## 范围

- scope：migration
- phase：r2
- rev：3
- 审查对象：`.review-diffs/manifest-r2-rev3.md` 中归属 migration 的 117 个文件（`adlo/**` 与 `.github/**`，基线 `5537c38..HEAD`）。逐字节比对 r2-rev2 与 r2-rev3 快照 diff，本轮实际改动仅 `adlo/browser-engine/src/cef_runtime.rs` 与 `adlo/crates/browser/src/download_manager.rs`（提交 `0d7cb73f0`）。
- 本轮仅核对清理轴：确认 r2-rev2 F1-F3 关闭，并检查死代码、冗余守卫、删除后的遗留防御与可删诊断日志是否有残留或回归；不审文档（P5 同步），未运行测试套件，未启动任何进程/端口。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1（`create_offscreen_browser_with_pump` 与 `cef_runtime.rs` 的 `allow(dead_code)`）：**已关闭**。全仓 grep `create_offscreen_browser_with_pump` 零命中，`open_tab`（`cef_runtime.rs:817`）直接调用私有 `create_offscreen_browser_with_downloads`；文件头现仅保留 `#![allow(unsafe_code)]`（`:9`），无 `allow(dead_code)`。原先被 allow 掩盖的死项一并清理：`Event` 枚举（`:114-168`）已无 `History` 变体，`osr_smoke` 分支（`:717-718`）同步移除；`cef_runtime.rs` 不再有 `len` / `is_empty` / `insert` 方法及 `CefSession::load_verified_extension` 包装（`engine_state.rs:321` 的真实方法仅由本文件测试 `:813` 消费，保留合理）；`close_tab_calls`（`:935-938`）与 `viewport_bounds`（`:948-954`）均标注 `#[cfg(test)]`，引用仅为测试断言（`:1720-1721`、`:1753-1754`）。
- F2（`download_manager.rs` 的 `NativeDownloadState` 状态机与恒量诊断字段）：**已关闭**。全仓 grep `NativeDownloadState` / `remove_operation` / `native_operation_state` / `has_native_op` / `query_operation_state` 均零命中；`pause_download`（`:831-916`）只保留 resumability 的真实分支（`Some(false)` / 未探测 `None` / `Some(true)`），原两处不可达 `match` 分支已删除；`resume_download` 不再有恒假 `CosmeticPaused` + `NativeDownloadState::InProgress` 分支，日志快照（`:857-862`、`:951-956`）不再输出常量字段；`cancel_download`（`:1207-1243`）无 `remove_operation` 调用。`CosmeticPaused` 仅作为持久化 `interrupt_reason` 字符串留在 `:902`，与前端既有契约一致。
- F3（`range_resume_inflight` 注释失效）：**已关闭**。字段注释（`download_manager.rs:145-148`）已改为仅说明防止手动 Range resume 并发追加，不再提 `resume_timestamps` 或自动重试；`try_claim_range_resume_inflight` 上方注释（`:1030-1034`）也已同步去掉旧字段说明；全仓 grep `resume_timestamps` 零命中。

## 新增发现

- 无。本轮两处增量删除未引入编译依赖断裂、契约字段变化或行为回归：`Event` 变体清理与 `osr_smoke` 匹配保持一一对应；`pause_download` / `resume_download` 删除的分支原本因 `native_operation_state` 恒返回 `Unknown` 而不可达，剩余路径与 DB 状态、resumability 判断一致。未发现新的死代码、冗余守卫、遗留防御或恒量日志。

## 结论

- 需修复项：0
- critical/high/medium/low：0 / 0 / 0 / 0
