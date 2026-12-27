# 运行活动与运行摘要

运行时透明度针对一次运行的元数据，不收集模型思维链、标准输出/错误或文件内容。实时终端输出走终端通道，审计与回放记录不替代用户数据。

## 事件和回放

Rust 在上下文、模型路由、补丁、审批、命令、错误等节点发版本化的 `digital-life://run-activity`，WebView 经 `subscribeRunActivity` 接收。运行摘要追加在对应的 assistant 消息后，实时更新 Context / Files / Search / Model / Commands / Patch / Approvals / Errors 分组，允许复制 JSON。

事件写 SQLite `run_activity_events`；后端在这张表的 `status` 列保存 `runId`。重启后不在内存的事件由 `run_activity_list_by_run_id(runId, limit?)` 查询。订阅是展示权限的子集，不授予 Renderer 特权，见 [任务治理](task-governance.md)。

## 顺序与保留

- `seq` 由进程内单调计数器分配；同一毫秒的事件也必须稳定排序。
- WebView 缓存按 run 有界。数据库在启动按 `updated_at` 清理并约束总行数，单 run 尽力保留最近约 5000 条；不是无限回放的承诺。
- 任务状态、审批明细各归自身表，不能由活动时间线替代。形状变化要同时验证写库、回放和摘要，历史快照不视为当前契约。
