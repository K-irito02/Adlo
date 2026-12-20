## 范围

- scope：rust-perf-telemetry
- phase：r2
- rev：1
- 审查文件（9 个，均按 manifest 归属）：`adlo/crates/adl-logging/src/lib.rs`、`adlo/crates/adl-logging/src/perf_telemetry.rs`、`adlo/crates/kernel/src/app_info.rs`、`adlo/crates/server/src/bin/adl-server.rs`、`adlo/crates/server/src/handlers/app.rs`、`adlo/crates/types/src/types/config.rs`、`adlo/crates/types/src/types/mod.rs`、`adlo/src-tauri/src/commands/app.rs`、`adlo/src-tauri/src/main.rs`
- 实跑：本轮未自行运行测试；R2 清理审查以 R2 rev1 快照 + 当前源码静态核对为准（R1 已提供 `cargo test -p adl-logging perf_telemetry` 等定向结果）。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- 无上一轮 finding。

## 新增发现

- 无。按 R2 清理范围（死代码、冗余守卫、多余防御、应删/降级诊断日志）逐项复核 r2 rev1 的 9 个文件：
  - `perf_telemetry.rs` 导出/包装：`lib.rs:7` 的 `pub mod perf_telemetry` 有跨 crate 消费方（`crates/server/src/handlers/app.rs:90`、`crates/server/src/bin/adl-server.rs:15`、`src-tauri/src/commands/app.rs:347`、`src-tauri/src/main.rs:63`）；模块内仅 `requested()`（`:19`）与 `apply_cli_args()`（`:38`）为 `pub`，`requested_from_lookup`（`:14`）、`cli_requested`（`:24`）、`apply_cli_args_with`（`:29`）均为私有，无冗余 `pub` 导出或仅测试调用的公开包装。
  - `RuntimeInfo.perf_telemetry_enabled`（`crates/types/src/types/config.rs:397`）：已被前端 `adlo/frontend/src/app/hooks/useAppStartup.ts:24` 实际消费；Rust 序列化字段名 `perfTelemetryEnabled` 与前端 `kernel/types.ts:416` 镜像契约一致，字段注释（`config.rs:394-395`）说明请求意图与构建通道能力分工，非死字段。
  - `LogManager` / `PerfLog` 既有有界写入（`perf.rs` 本轮未改动）：`append_perf_log` 仍由 `write_perf_telemetry` 命令（`src-tauri/src/commands/app.rs:370-380`）与手动 `window.__adlPerf` 入口消费，按需求 Q2 保留；无本轮新增的冗余守卫或可删除防御。
  - `main.rs` / `adl-server.rs` 接线：各仅新增一行 `perf_telemetry::apply_cli_args(&argv)`，与既有 `LogOverrides::from_cli_args(...).export_to_env()` 同构且位置相邻；两入口各自独立进程启动路径，无重复或可简化的共享层。
  - 测试断言：`crates/types/src/types/mod.rs:159-170` 的序列化名断言、缺字段 serde default 断言与显式 `true` 反序列化断言分别约束不同契约，无重复；`perf_telemetry.rs:51-86` 三个用例覆盖 trim 后 `1`、精确 flag 匹配与写入器接缝，标题与断言一致、无空断言。注释与最终实现逐句一致，未发现漂移或绝对措辞。
  - 诊断日志：本轮 Rust 改动未新增诊断日志，无应删/降级的日志。

## 记录不修

- `adlo/crates/adl-logging/src/perf_telemetry.rs:38`：`apply_cli_args` 返回 `bool`，两处调用点（`adlo/src-tauri/src/main.rs:63`、`adlo/crates/server/src/bin/adl-server.rs:15`）均丢弃返回值。复核维持记录不修：该函数有两处生产调用方，并非无调用方的 `pub` 包装；`bool` 表示本次 flag 是否命中，与私有接缝 `apply_cli_args_with` 及单测断言一致，不会误导；改为 `()` 仅属可选 API 简化，不修复任何行为或事实错误，按简报「纯风格 / 可选优化」不升级为需修复项。
- `perf_telemetry.rs:38-45` 公开包装中的 `std::env::set_var` 闭包本体未被单测直接执行（同 R1 记录）；实际进程写入依赖 `apply_cli_args_with` 测试接缝，且并行 Rust 单测中直接改进程环境不安全。属可选强化，记录不修。
- `docs/**`、ADR-0055 / `GLOSSARY.md`、进度文件与 `.agents/skills/adlo-release` 的事实/措辞同步属 P5，不在 R1/R2 主表。

## 结论

- 需修复项：0
- critical/high/medium/low：0/0/0/0
