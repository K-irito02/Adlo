## 范围

- scope：rust-wsl-ipc
- phase：r1
- rev：2
- 审查文件（按 `.review-diffs/manifest-r1-rev2.md` 归属，共 10 个）：`adlo/crates/adl-env/src/lib.rs`、`adlo/crates/adl-env/src/wsl.rs`、`adlo/crates/pty/src/shell_resolver.rs`、`adlo/crates/server/src/handlers/env.rs`、`adlo/crates/server/src/router.rs`、`adlo/frontend/src/httpBridge.ts`、`adlo/frontend/src/mock/mock-env.ts`、`adlo/frontend/src/shared/ipc/__tests__/env-parity.test.ts`、`adlo/frontend/src/shared/ipc/env.ts`、`adlo/frontend/src/tauri-bridge/tauri-env.ts`。
- 需求真源：`docs/root-cause-to-close/2026-12/progress-2026-12-25-221006.md`（事项 1 / 事项 2 的边界列表与桥接/后端规格）。
- 上下文只读核对：`wslProfileGuard.ts`、`TerminalSettings.tsx`、`handlers/env.rs`、`preview-bridge/index.ts`、`tauri-bridge/index.ts`、`mock-bridge.ts`；未运行测试/门禁，未启动 dev server 或后台进程（无端口占用）。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1（medium，正确性 / Spec）已关闭：`adl-env/src/wsl.rs:28-77` 新增 `run_command_with_timeout`，以 `try_wait` + 硬截止时间轮询，超时 `child.kill()` 并 `wait()` 后返回 `RunCommandError::Timeout`；`detect()` 在 Windows 路径调用它（`WSL_DETECT_TIMEOUT = 5s`），超时映射为 `AppError::Internal("wsl.exe detection timed out after 5s")`，`handlers/env.rs:154-163` 经 `spawn_blocking` 等待的 future 有界返回，不再无限挂起。新增测试 `run_command_with_timeout_kills_slow_child` 与 `run_command_with_timeout_reports_missing_binary` 覆盖超时与缺失二进制分支；删掉超时判定/`kill` 后前者会变红。前端 `TerminalSettings.tsx:92-124`、`wslProfileGuard.ts:95-109` 在 `result.ok === false` 或 reject 时走既有失败提示分支，超时不再让检测按钮永久停在 `detecting`。
- F2（medium，正确性 / Spec）已关闭：`adl-env/src/wsl.rs:88-104` 抽出 `parse_detect_output(success, exit_code, text)`，非零退出仅在命中已知「无已安装发行版」提示（英文 / 简中 / 繁中，`is_no_distributions_notice`）时返回 `supported:true, distros:[]`，其余返回带 exit code 与输出文本的 `Err`，`detect()` 在 `:229-230` 映射为 `AppError::Internal`。`TerminalSettings.tsx:97-101` 对 `!result.ok` 只置 `error` 并弹错误 toast，不调用 `reconcileWslProfilesAfterDetection`；`wslProfileGuard.ts:97-100` 对 `!result.ok || !supported` 只弹 `terminalWslProbeFailed` 并返回 `false`，不调用 `reportMissingWslProfile`，因此 `wsl.exe` 执行失败不会再被误报为空列表而把已注入项标 `deleted` 或移出三处菜单。新增测试 `parse_detect_output_rejects_nonzero_failure`、`parse_detect_output_keeps_empty_state_for_no_distributions_notice` 覆盖失败提示与合法空态两种输入。
- F3（low，设计 / Standards）已关闭：`wsl.rs` 中 `decode_wsl_output`（`:130`）、`parse_wsl_list_output`（`:152`）已改为私有 `fn`；`shell_resolver.rs:160` 的 `wsl_distro_name` 已改为私有 `fn`；跨 crate 消费的 `adl_env::wsl::detect` 与 `WslDetectionResult` / `WslDistroInfo` 保留 `pub`，`lib.rs:29` 的 `pub mod wsl` 为真实跨 crate 入口。附带收窄的 `HttpBridgeOptions`（`httpBridge.ts:175`）、`EnvEffectiveSource` / `EnvNetState`（`env.ts:4,15`）全仓仅本文件引用，无外部消费方，收窄不破坏导入。
- F4（low，文档 / Standards）已关闭：`shell_resolver.rs:98-122` 的 recovery 指南新增第 4 项「WSL 发行版（wsl:<发行版名>）」并说明在「终端」设置组检测、注入；`:126-131` `message()` 的期望列表更新为 `powershell, cmd, bash, or wsl:<distro>`，`:81-84` 注释同步。`empty_wsl_profile_is_rejected` 断言空 `wsl:` 输入的错误消息同时包含 `wsl:<distro>` 与 `wsl:<发行版名>`，删掉文案更新后该断言会变红。
- 桥接回归核对：`httpBridge.ts:1316` 将 `detectWsl` 接到 `POST /env/wsl-detect`，`router.rs:165` 已注册 `handlers::env::wsl_detect`，`tauri-env.ts:20` 转发 `httpEnv.detectWsl`，`mock-env.ts:120` 返回 `{ supported:false, distros:[] }` 且注释准确；`preview-bridge/index.ts:110` 直接复用 `createHttpBridge`，无需单独接线；`env-parity.test.ts:32` 已登记 `detectWsl` 键。五个文件均满足双端一致性。

## 新增发现

- 无。

## 记录不修

- `adl-env/src/wsl.rs:79-84` `is_no_distributions_notice` 仅识别英文 / 简中 / 繁中三种「无已安装发行版」提示；其它语言 Windows 上若 `wsl.exe` 对空列表非零退出，会返回 `Err` 并显示检测失败 toast（安全失败，不会误标 `deleted`）。当前目标用户语言覆盖已足够，属可接受的边界取舍，不计需修复。
- `adl-env/src/wsl.rs:28-77` 超时路径 `kill`/`wait` 后直接返回，不 join 已启动的 stdout/stderr 读取线程；若子进程派生持有管道的孙进程，读取线程会存活到该孙进程退出（`wsl.exe --list --verbose` 不派生常驻子进程，且读取线程不阻塞调用方返回）。纯健壮性细节，不计需修复。
- `env-parity.test.ts` 仍只锁定 `detectWsl` 键存在，未断言 mock 返回的 `supported:false` 值；`mock/__tests__/mock-env.test.ts` 未新增 `detectWsl` 用例。属可选测试加强，不计需修复。

## 结论

- 需修复项：0
- critical/high/medium/low：0 / 0 / 0 / 0
