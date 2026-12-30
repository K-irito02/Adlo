# 05: 首启环境向导垂直切片

**What to build:** 全新数据根首次启动时自动进入首启环境向导，按固定顺序 `node → git → bash → cef → dsh → opencode` 展示逐项状态、进度、错误与重试，单项失败跳过继续并在结束后汇总失败项；向导可关闭、不阻塞主壳，完成或关闭状态持久化并可从环境设置页重新打开，且与环境设置页共用同一后端状态与动作。

**Blocked by:** 03: 环境依赖状态、来源选择与 CEF 四来源垂直切片；04: 环境安装与卸载异步任务垂直切片

**Status:** done (2026-12-31)

- [x] 全新数据根且无完成记录时首次启动自动显示向导；已完成或用户关闭后状态持久化，后续启动不再强制弹出，可从环境设置页重新打开
- [x] 固定顺序 `node → git → bash → cef → dsh → opencode`，逐项展示状态、进度、错误与重试；单项失败跳过并继续；结束后汇总失败项，支持重试与再次尝试
- [x] 向导可关闭或继续进入主壳，不阻塞主壳使用
- [x] 向导与环境设置页共用同一后端状态与动作（同一来源与状态源），CEF 行可查看或选择来源并遵循相同来源规则
- [x] 服务端提供向导状态读取与完成/关闭状态持久化等价接口（如 `GET /api/v1/env/wizard` 与 `POST /api/v1/env/wizard-done`），真实进程临时数据根契约测试覆盖首次启动、完成、关闭与跨重启恢复
- [x] 向导界面使用 M0 组件与设计系统；`--scene wizard` 的 key 断言、交互脚本与亮/暗截图生成 golden 并通过
- [x] 真实服务联调覆盖首次启动自动进入、完成/关闭、重新打开与共用状态验证

**Evidence (2026-12-31):**

- 状态与持久化：`adlo-adapters/config.rs` `wizard.json → WizardState{required=!completed&&!dismissed}`；服务端 `GET /env/wizard`、`POST /env/wizard-done`（completed/dismissed/reopen）。真实进程 `wizard_dismissed_and_completed_state_persists_across_restarts` 覆盖全新 `required=true`、关闭后跨重启保持、reopen 回到 required、completed 后跨重启完成；`/env/status.wizard` 同源。
- 自动进入/关闭/重开：`apply_env` 在首次加载且未抑制时按 `wizard.required` 打开叠层；`CloseWizard` 发 `WizardDone(Dismissed)` 并隐藏，不阻塞主壳；`CompleteWizard` 发 Completed；环境页 `env-open-wizard` 发 Reopen 并显示；设置/环境 fixture 场景通过 `suppress_wizard_autoshow` 不遮挡，`wizard` 场景正常显示。
- 顺序/失败跳过/重试：`start_wizard_run` + `advance_wizard` 按固定 `DEP_ORDER` 逐项选择非 Ready 依赖发 `Install`，`EnvTaskUpdated` 终态记录失败并继续下一项，全部结束汇总 `failed`，支持 `WizardStart` 再次尝试与单行 `RetryDep`；`apply_status` 在依赖恢复 Ready 后清理失败项。单测 `wizard_runner_advances_after_failure_and_skips_ready_dependencies` 覆盖 node 跳过、git 失败、继续 cef/dsh。
- 共用状态：向导与环境页都读取 `AppState.environment.deps/tasks`，所有按钮 dispatch 同一 `Action::{Install, SelectSource, ...}` / Reducer / Effect，不维护第二套来源。CEF 行支持四模式来源选择与自定义错误反馈（同 M1 03）。
- UI/场景：`--scene wizard` tree 293 elements，六步 `wizard-step-*`/`wizard-status-*`、失败汇总 `wizard-summary`、`wizard-failed-git/cef`、重试 `wizard-retry-*`、开始/跳过/完成按钮；真实服务场景 `live2-wizard-tree.json` 六步与 start/close/complete 通过；`wizard_scene_lists_six_ordered_steps_failures_and_actions` 覆盖关闭后回到 `shell-root`。
- 截图 golden：`wizard-light.png`、`wizard-dark.png`（1280×800）。
