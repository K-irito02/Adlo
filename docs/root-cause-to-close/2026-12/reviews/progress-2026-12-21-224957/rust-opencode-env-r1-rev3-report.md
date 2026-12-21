## 范围

- scope：rust-opencode-env
- phase：r1
- rev：3
- 快照文件：`adlo/crates/pty/src/managed_bins.rs`、`adlo/crates/pty/src/rust_pty_impl.rs`、`adlo/crates/server/src/handlers/harness.rs`（均按 `.review-diffs/manifest-r1-rev3.md` 最新 rev3 完整 diff 审查）
- 需求真源：`docs/root-cause-to-close/2026-12/progress-2026-12-21-224957.md` 事项 1（含用户 2026-12-21 追加要求：不管 1.x 兼容；所有包线不再注入 `OPENCODE_DISABLE_AUTOUPDATE`，并从强制托管键集合移除；保留 2.x live-home/XDG/Git Bash/对账链路）
- 只读审查；未运行测试 / 门禁；未启动任何进程或占用端口。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- 无上一轮 finding（rev2 为零问题；本轮因用户追加要求改动代码后按完整快照重新审查）。

## 新增发现

- 无。

### 双轴核对摘要（不构成 finding）

- Spec：`managed_terminal_env` 不再写入 `OPENCODE_DISABLE_AUTOUPDATE`（初始化为空 `Vec`，仅按标志/包线追加 `OPENCODE_DB` 与 2.x 变量）；`is_forced_managed_key` 仅保留 `XDG_DATA_HOME` / `XDG_STATE_HOME`；2.x 的 `OPENCODE_TEST_HOME` / `XDG_CONFIG_HOME` / `XDG_CACHE_HOME` / `OPENCODE_GIT_BASH_PATH` 及 live exe 对账链路原样保留，与调整后需求一致。`read_live_exe_version` 的 `--version` 探测子进程仍单独设置该变量，属读取版本号时避免副作用的探针，不属于宿主托管终端环境注入，不与决定冲突。
- 测试有效性（删除性推演）：`harness.rs` 中 `managed_env_switches_session_db_isolation_by_flag` 覆盖 v1 独立库 / v1 共用库 / v2 独立库 / v2 共用库，若恢复任一包线注入或删除 v2 live-home 变量，对应 `assert!`/`env.len()`/`is_empty()` 断言即变红；`refresh_managed_bins_injects_version_without_isolating_session_db` 经公共刷新入口覆盖 v1 与 v2，断言全局托管 env 不含该键且 v2 含 `OPENCODE_TEST_HOME`，删修复即红；`xdg_isolation_keys_override_user_values` 对 `OPENCODE_DISABLE_AUTOUPDATE` 取反断言，重新加入强制键集合即红。标题与断言一致。
- Standards：三处改动函数/谓词的相邻注释与最终行为逐句相符（`harness.rs:415-416,432-433`、`managed_bins.rs:87-91`、`rust_pty_impl.rs:27-28,45-47`），无残留「禁用后台检查」「强制键含 `OPENCODE_DISABLE_AUTOUPDATE`」等旧表述；无新增 `pub`、无兼容层/迁移分支、无新依赖或跨层调用；未出现绝对断言措辞。

## 记录不修

- `docs/adr/0010-hosted-opencode-database-isolation.md` 与 `docs/adr/0011-opencode-2x-package-line.md` 仍记载注入 `OPENCODE_DISABLE_AUTOUPDATE=1`（及进度文件 P5 台账中「1.x 保留」的既有修法描述已与用户最新决定不符）——文档/ADR 漂移留 P5 用 `domain-modeling` 统一同步，不在 R1/R2 范围。
- `docs/root-cause-to-close/2026-12/progress-2026-12-21-224957.md` 摘要/测试接缝段仍写有「v1 保留禁用」「方案 A 期望值真源（v2 恢复通知、1.x 保持保护）」等已被用户追加要求取代的表述——P5 同步进度文件。

## 结论

- 需修复项：0
- critical/high/medium/low：各 0
