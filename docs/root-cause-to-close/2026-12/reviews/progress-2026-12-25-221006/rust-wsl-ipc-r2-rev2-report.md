## 范围

- scope：rust-wsl-ipc
- phase：r2
- rev：2
- 审查文件（按 `.review-diffs/manifest-r2-rev2.md` 归属，共 10 个）：`adlo/crates/adl-env/src/lib.rs`、`adlo/crates/adl-env/src/wsl.rs`、`adlo/crates/pty/src/shell_resolver.rs`、`adlo/crates/server/src/handlers/env.rs`、`adlo/crates/server/src/router.rs`、`adlo/frontend/src/httpBridge.ts`、`adlo/frontend/src/mock/mock-env.ts`、`adlo/frontend/src/shared/ipc/__tests__/env-parity.test.ts`、`adlo/frontend/src/shared/ipc/env.ts`、`adlo/frontend/src/tauri-bridge/tauri-env.ts`。
- 需求真源：`docs/root-cause-to-close/2026-12/progress-2026-12-25-221006.md`。
- 本轮聚焦 R2 rev1 的 3 条清理项关闭复核，以及 rev2 新增清理（未使用导出收窄）是否引入回归。只读核对，未运行测试/门禁，未启动 dev server 或后台进程（无端口占用）。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1（medium，`wsl.rs` Windows-only 私有项缺平台门控）— **已关闭**。`wsl.rs:12-21` 的 `HashMap` / `Read` / `Command, Output, Stdio` / `Duration, Instant` 导入，`:25-34` 的 `WSL_DETECT_TIMEOUT` 与 `RunCommandError`，`:38-44` 的 `run_command_with_timeout`，`:90-96` 的 `is_no_distributions_notice`，`:100-111` 的 `parse_detect_output`，`:137-140` 的 `decode_wsl_output`，`:160-163` 的 `parse_wsl_list_output` 均已加 `#[cfg(any(windows, test))]`；公开类型 `WslDistroInfo` / `WslDetectionResult` 与 `pub fn detect` 保持两平台可见，非 Windows 分支（`detect()` 的 `#[cfg(not(windows))]` 块）不再引用任何被门控项，非 Windows 非测试构建不再产生 `dead_code` 警告。
- F2（low，`wsl.rs` 未使用 `Deserialize` derive）— **已关闭**。`wsl.rs:18` 仅导入 `serde::Serialize`；`WslDistroInfo`（`:119`）与 `WslDetectionResult`（`:128-129`）derive 已收窄为 `Debug, Clone, PartialEq, Eq, Serialize`，全仓无 `Deserialize` 消费方。
- F3（low，`wsl.rs` 冗余 `output.stderr.is_empty()` 外层守卫）— **已关闭**。`wsl.rs:230-237` 现为 `let stderr = decode_wsl_output(&output.stderr); if !stderr.trim().is_empty() { ... }`，外层重复守卫已删除，空 stderr 行为不变。

## 新增发现

- 无。rev2 的导出收窄（`httpBridge.ts:175` 的 `HttpBridgeOptions`、`shared/ipc/env.ts:4` 的 `EnvEffectiveSource` 与 `:15` 的 `EnvNetState` 改为非导出）已全仓检索确认无外部导入方，仅本文件内使用，无编译/契约回归。四端桥接（http/tauri/mock/preview 经 mock-bridge）与 `env-parity.test.ts` 的 `detectWsl` 键一致。

## 记录不修

- `adl-env/src/wsl.rs:141-143,154` 的 `bytes.is_empty()` 早退与 BOM 清理属对 `wsl.exe` 外部输出的合理边界校验（R2 rev1 已记录）。
- `adl-env/src/wsl.rs:87-88` 读取线程 `join().ok()` 后回退空输出，仅在线程 panic 时触发（R2 rev1 已记录）。
- `adlo/crates/pty/src/shell_resolver.rs` 的 WSL 解析分支 `tracing::debug!` 与同文件既有解析分支日志风格一致，属生产 debug 日志（R2 rev1 已记录）。
- `adlo/crates/server/src/handlers/env.rs:155-161` 的 `let result = async { ... }.await;` 包装属可选风格简化（R2 rev1 已记录）。
- `adlo/frontend/src/shared/ipc/__tests__/env-parity.test.ts:32` 仅锁 `detectWsl` 键存在，未断言 mock 返回值 `supported: false`，属可选测试加强（R2 rev1 已记录）。

## 结论

- 需修复项：0
- critical/high/medium/low：0 / 0 / 0 / 0
