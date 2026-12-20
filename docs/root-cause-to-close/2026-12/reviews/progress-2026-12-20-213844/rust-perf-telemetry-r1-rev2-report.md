## 范围

- scope：rust-perf-telemetry
- phase：r1
- rev：2
- 审查文件（9 个，均按 manifest 归属）：`adlo/crates/adl-logging/src/lib.rs`、`adlo/crates/adl-logging/src/perf_telemetry.rs`、`adlo/crates/kernel/src/app_info.rs`、`adlo/crates/server/src/bin/adl-server.rs`、`adlo/crates/server/src/handlers/app.rs`、`adlo/crates/types/src/types/config.rs`、`adlo/crates/types/src/types/mod.rs`、`adlo/src-tauri/src/commands/app.rs`、`adlo/src-tauri/src/main.rs`
- 实跑：本轮未自行运行测试；测试有效性按源码 + 删除性推演判断（主代理派发说明提供 `cargo test -p adl-logging perf_telemetry` 3 passed、`cargo test -p adl-types --lib tests::app_info_serializes` 1 passed）。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1：已关闭。`perf_telemetry.rs:9,11` 的 `PERF_TELEMETRY_ENV` / `PERF_TELEMETRY_FLAG` 已为私有 `const`，`:14` 的 `requested_from_lookup` 与 `:24` 的 `cli_requested` 已为私有 `fn`；模块内仅 `:19` 的 `requested()` 与 `:38` 的 `apply_cli_args()` 保持 `pub`，跨 crate 消费点为 `crates/server/src/handlers/app.rs:90`、`crates/server/src/bin/adl-server.rs:15`、`src-tauri/src/commands/app.rs:347`、`src-tauri/src/main.rs:63`，`lib.rs:7` 的 `pub mod perf_telemetry` 有上述消费方。全工作区检索确认四项无其它引用；同文件 `#[cfg(test)]` 子模块通过 `use super::*` 访问私有项，无需 `pub`。
- F2 ①：已关闭。`perf_telemetry.rs:29-35` 新增私有 `apply_cli_args_with(args, write_env)` 测试接缝，公开包装 `apply_cli_args`（`:38-45`）调用它并传入 `std::env::set_var` 闭包；用例 `apply_cli_args_writes_env_only_when_flag_present`（`:75-86`）断言无 flag 时返回 `false` 且写入列表为空、有 flag 时返回 `true` 且恰好写入 `(ADL_PERF_TELEMETRY, "1")`。删除性推演：删掉 `if !cli_requested(args) return false` 守卫 → 无 flag 时写入列表非空、第一条断言变红；删掉 `write_env(...)` 行 → 写入列表为空、有 flag 断言变红；删掉 `true` 返回或改错键/值 → 对应断言变红。公开包装 `apply_cli_args` 自身只做一行 `std::env::set_var` 适配，未直接由单测触发（进程环境为全局状态，Repo 已有并行单测污染先例：`crates/credential/src/lib.rs:29`、`crates/server/src/env_path.rs:226`）；该边界与上轮建议的「公开包装仍调用 `set_var`、用例走可注入写入器接缝」一致，也与同文件 `requested_from_lookup` / `LogOverrides::from_lookup` 的既有测试接缝同构，视为可接受的测试边界（残余说明见「记录不修」）。
- F2 ②：已关闭。`crates/types/src/types/mod.rs:161-170` 在原序列化断言之外，将序列化结果转 `Value` 后删除 `runtime.perfTelemetryEnabled` 反序列化，断言 `!without.runtime.perf_telemetry_enabled`；再把字段设为 `true` 反序列化，断言 `enabled.runtime.perf_telemetry_enabled`。删除性推演：删掉 `config.rs:396` 的 `#[serde(default)]` → 缺字段反序列化返回 `Err`、`:166` 的 `unwrap()` panic，用例变红；若字段恒反序列化为 `false` → `:170` 断言变红。注释与断言行为一致，无绝对措辞漂移。

## 新增发现

- 无。按 Spec 与 Standards 复核 rev2 的 9 个文件：`RuntimeInfo.perf_telemetry_enabled`（`config.rs:394-397`）带 `#[serde(default)]`，`requested()` 在 `crates/server/src/handlers/app.rs:90` 与 `src-tauri/src/commands/app.rs:347` 两条上报路径接线，两个启动入口（`adl-server.rs:15`、`main.rs:63`）在读取 `RuntimeInfo` 前调用 `apply_cli_args`；模块注释（`perf_telemetry.rs:1-6`）、`config.rs:394-395` 与 `apply_cli_args` 的 SAFETY 注释（`:40`）和实现及既有 `LogOverrides::export_to_env` 约定一致；`kernel/src/app_info.rs:95` 夹具补 `false` 为字段同步，无行为回归。

## 记录不修

- `apply_cli_args` 公开包装中的 `std::env::set_var` 闭包本体未被单测直接执行（删掉该行并静默参数则现有单测仍绿），但实际进程写入依赖 `apply_cli_args_with` 接缝，且在并行 Rust 单测中直接改进程环境不安全；如后续要锁死公开包装，可在独立进程的集成测试中调用 `apply_cli_args` 后断言 `requested()` 为真。属可选强化，记录不修。
- `perf_telemetry.rs:38-45`：`apply_cli_args` 返回 `bool`，两处调用点（`src-tauri/src/main.rs:63`、`crates/server/src/bin/adl-server.rs:15`）仍丢弃返回值；可简化返回 `()`，属可选清理，维持记录不修。
- `docs/**`、ADR-0055 / `GLOSSARY.md`、进度文件与 `.agents/skills/adlo-release` 的事实/措辞同步属 P5，不在 R1/R2 主表。

## 结论

- 需修复项：0
- critical/high/medium/low：0/0/0/0
