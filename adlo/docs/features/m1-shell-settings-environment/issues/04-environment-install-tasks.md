# 04: 环境安装与卸载异步任务垂直切片

**What to build:** 为环境依赖的安装、更新与卸载交付真实的后端异步任务与界面反馈：任务具有明确状态机、进度与错误，可重试与取消，进度经 WebSocket 推送到界面并驱动依赖行状态更新；任务冲突返回结构化错误，不伪造成功。

**Blocked by:** 03: 环境依赖状态、来源选择与 CEF 四来源垂直切片

**Status:** done (2026-12-31)

- [x] 任务状态机覆盖 `idle` / `running` / `succeeded` / `failed` / `cancelled`，包含进度、错误、重试与取消语义，并有领域层与适配层测试
- [x] 服务端落地 `POST /api/v1/env/install`、`POST /api/v1/env/uninstall`、必要时 `POST /api/v1/env/cancel`，并通过 `env.task.progress` 与 `env.status.changed` 事件推送带 `protocolVersion` 的更新
- [x] 同一依赖的任务冲突、未知依赖或无效操作返回结构化错误，不静默忽略
- [x] 安装/卸载任务真实改变环境状态或产生可重试错误；日志对敏感路径与凭据脱敏
- [x] Environment 设置页的安装/更新、卸载按钮触发真实任务，显示进度、成功/失败状态、行内错误与重试/取消入口；任务期间正确禁用冲突操作
- [x] 真实 `adlo-server` 临时数据根集成测试覆盖任务状态转换、进度事件、失败重试、取消与任务冲突
- [x] 无头场景与交互脚本覆盖任务进度与错误反馈，亮暗截图通过

**Evidence (2026-12-31):**

- 领域 `adlo-domain/src/task.rs`：`idle/running/succeeded/failed/cancelled`、进度单调不越界、终态拒绝后续操作、同依赖 Conflict；单测 `lifecycle_runs_progress_succeeds`、`running_task_blocks_same_dependency`、`failure_records_error_and_cancel_is_terminal`、`invalid_progress_is_rejected`。适配器 `install_dep/uninstall_dep` 用真实文件复制/删除并响应取消标志，测试覆盖成功、卸载、取消与无源可重试错误。
- 服务端：`POST /env/install`、`/env/uninstall`、`/env/cancel`；每次进度经 `env.task.progress`（payload `{task}`，含 `protocolVersion` 信封）广播，任务结束广播 `env.status.changed`。同依赖并发任务返回 409 `task_conflict`，未知依赖 `invalid_dependency`，取消无运行任务返回 404 `not_found`。
- 真实进程测试 `install_uninstall_tasks_emit_progress_conflict_cancel_and_failure`：安装 node 成功写入 `env-hosted/node/24.22.1/node.exe` 并状态变为 host/ready；卸载删除目录；取消得到 `cancelled`；无源 dsh 任务失败带 error 且可再次尝试（attempt=2）；任务运行期间再次安装返回 409。
- 脱敏：`adlo-adapters/src/logging.rs` `redact` 掩码 `token/password/api_key/secret/authorization`、`Bearer` 与用户 home 前缀；单测 `redact_masks_credentials_and_bearer_tokens`、`redact_keeps_ordinary_words`、`log_level_filters_and_writes_file`。
- UI：环境行 `env-install-*` / `env-uninstall-*` / `env-task-*` / `env-progress-*` / `env-task-error-*` / `env-retry-*` / `env-cancel-*`；任务运行期间同依赖按钮禁用，失败/取消显示行内错误与重试。场景 fixture 中 dsh 处于 running 62% 显示进度与取消按钮；`environment_scene_shows_six_rows_cef_error_custom_input_and_task_progress` 断言。
- 截图 golden：`settings-environment-{light,dark}.png`（含任务进度/取消与 CEF 错误）。
