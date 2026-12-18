## 范围

- scope：backend
- phase：r2
- rev：3
- 覆盖文件：manifest `## Scope ownership` 中 `backend` 的 21 个文件（`adlo/crates/**`、`adlo/src-tauri/**`）。
- 本轮后端相对 rev2 仅有 `adlo/crates/adl-logging/src/perf.rs` 变化（`append_at` 可见性收紧），其余 20 个文件快照与 rev2 逐字节相同；重点复核 rev2 的 F1 是否关闭，并检查 rev3 是否引入新问题。R1 为 0。
- 未运行测试套件；未修改源码/测试；仅写入本报告文件。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1（`perf.rs:60` `append_at` 仍为 `pub(crate)`）——已关闭：当前源码 `adlo/crates/adl-logging/src/perf.rs:60` 已是私有 `fn append_at(&self, line: &str, now_secs: i64) -> LogResult<()>`；唯一生产调用是同文件 `append`（:57），测试位于同文件 `mod tests` 子模块（:165 起，通过 `use super::*` 访问），无需放宽可见性；行为无变化。
- F2（`perf` 导出面扩张 + 冗余 `#[allow(dead_code)]`）——保持已关闭：rev2 已收口 `mod perf` 为私有、`PERF_*` 与 `with_limits`/`prune` 私有、`manager.rs` 冗余 `#[allow(dead_code)]` 已删除；相关文件 rev3 快照与 rev2 逐字节一致。
- F3（`should_emit_history_changed_at` 无消费者 `pub(crate)`）——保持已关闭：`browser_events.rs:50` 私有函数在 rev2 已恢复，rev3 快照与 rev2 一致。

## 新增发现

- 无。

## 记录不修

- `download_manager.rs:2345`：`get_record` 改为 `pub` 后未补文档注释，属 R1 已记录的纯风格项，非 R2 清理缺陷。
- `download_commands.rs:296,319,336,374,431,455,507`：async 命令中仍有单行 SQLite 的同步 `get_record` 调用，属 R1 已记录的可选后续优化，不影响本轮清理目标。
- `commands/browser.rs:369-376,2185-2192`：两处 cooldown 表的过期 `retain` + 上限淘汰为同形逻辑，可抽共享 helper，属可选重构而非清理必需项。
- `perf_log`/`append_perf_log`（`commands/app.rs:375`）与 `cleanup_history_dedup`（`commands/browser.rs:737`、`browser_webview.rs:213`、`crates/browser/src/lib.rs:31`）均有真实跨 crate 消费方，可见性保留合理。
- 文档/进度文件措辞漂移留 P5 同步，不在本报告需修复范围。

## 结论

- 需修复项：0
- critical/high/medium/low：各 0 / 0 / 0 / 0。
