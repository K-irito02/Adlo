# 04: 环境安装与卸载异步任务垂直切片

**What to build:** 为环境依赖的安装、更新与卸载交付真实的后端异步任务与界面反馈：任务具有明确状态机、进度与错误，可重试与取消，进度经 WebSocket 推送到界面并驱动依赖行状态更新；任务冲突返回结构化错误，不伪造成功。

**Blocked by:** 03: 环境依赖状态、来源选择与 CEF 四来源垂直切片

**Status:** ready-for-agent

- [ ] 任务状态机覆盖 `idle` / `running` / `succeeded` / `failed` / `cancelled`，包含进度、错误、重试与取消语义，并有领域层与适配层测试
- [ ] 服务端落地 `POST /api/v1/env/install`、`POST /api/v1/env/uninstall`、必要时 `POST /api/v1/env/cancel`，并通过 `env.task.progress` 与 `env.status.changed` 事件推送带 `protocolVersion` 的更新
- [ ] 同一依赖的任务冲突、未知依赖或无效操作返回结构化错误，不静默忽略
- [ ] 安装/卸载任务真实改变环境状态或产生可重试错误；日志对敏感路径与凭据脱敏
- [ ] Environment 设置页的安装/更新、卸载按钮触发真实任务，显示进度、成功/失败状态、行内错误与重试/取消入口；任务期间正确禁用冲突操作
- [ ] 真实 `adlo-server` 临时数据根集成测试覆盖任务状态转换、进度事件、失败重试、取消与任务冲突
- [ ] 无头场景与交互脚本覆盖任务进度与错误反馈，亮暗截图通过
