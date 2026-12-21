## 范围

- scope：rust-opencode-env
- phase：r2
- rev：2
- 文件：`adlo/crates/pty/src/managed_bins.rs`、`adlo/crates/pty/src/rust_pty_impl.rs`、`adlo/crates/server/src/handlers/harness.rs`
- 需求真源：`docs/root-cause-to-close/2026-12/progress-2026-12-21-224957.md` 事项 1（不再按包线区分；不注入 `OPENCODE_DISABLE_AUTOUPDATE` 并移出强制托管键；保留 2.x live-home / XDG / Git Bash / 对账链路）。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1 [low/Standards] 已关闭。`adlo/crates/pty/src/rust_pty_impl.rs:27` 的文档注释改为点名 `XDG_DATA_HOME` / `XDG_STATE_HOME`，`:47` 的行内注释同步改为 `XDG_DATA_HOME / XDG_STATE_HOME`；与 `managed_bins.rs:90-92` 的 `is_forced_managed_key` 实际实现一致，不再用 `XDG_*` 或 `OPENCODE_DISABLE_AUTOUPDATE` 泛指强制键。

## 新增发现

- 无。

### 核验记录（非 finding）

- Spec：`harness.rs:432-434` 不再向托管环境注入 `OPENCODE_DISABLE_AUTOUPDATE`，且 v1 / v2 均不区分包线注入该键；`managed_bins.rs:90-92` 已将其移出强制覆盖键，用户自设值按普通继承环境保留。2.x 的 `OPENCODE_TEST_HOME` / `XDG_CONFIG_HOME` / `XDG_CACHE_HOME` / `OPENCODE_GIT_BASH_PATH` 与独立会话库下的 `XDG_DATA_HOME` / `XDG_STATE_HOME`、`OPENCODE_DB`、live exe + 对账链路均未改动。
- 注释：`harness.rs:415-416`、`:432-433` 及测试注释 `:1463-1475`、`:1503-1504` 与最终行为逐句相符；`rust_pty_impl.rs:27,45-47` 与 `managed_bins.rs:87-89` 一致。
- 测试有效性（删除性推演）：若恢复注入 `OPENCODE_DISABLE_AUTOUPDATE`，`harness.rs` 的 `refresh_managed_bins_injects_version_without_isolating_session_db`（:1415-1418、:1429-1432）、`managed_env_switches_session_db_isolation_by_flag`（:1465 计数、:1468、:1472、:1490-1493、:1508-1511）会变红；若把该键重新加回强制集合，`managed_bins.rs:240` 的 `assert!(!is_forced_managed_key("OPENCODE_DISABLE_AUTOUPDATE"))` 会变红。
- `harness.rs:492` 的 `read_live_exe_version` 仅在探测 `--version` 的子进程中设置该变量，不属于终端托管环境注入，不影响本需求。

## 记录不修

- 进度文件与 ADR-0010 仍记载旧的「v1 保留禁用 / 强制键」口径（含进度文件 P5 台账），属文档同步项，留 P5 处理。

## 结论

- 需修复项：0
- critical/high/medium/low：各 0。
