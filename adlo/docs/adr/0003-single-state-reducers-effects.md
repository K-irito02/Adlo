# 单一根 State、纯更新、Effect 与显式状态机

Rune 应用持有单一根 `AppState`，按域组合子状态；状态转换由纯 `Update` / Reducer 完成，不执行 I/O，也不直接 spawn 异步任务。所有副作用统一描述为 `Effect` / 命令，经队列在帧外由 executor 执行，异步结果通过 `rune::Latest`、请求 ID 或代际 ID 回传事件后重新进入纯更新。首启向导、安装任务、保存冲突、终端与浏览器生命周期等复杂流程使用显式 enum 状态机。

## Considered Options

- 每域独立状态与 Runtime 加消息总线：过度复杂。
- 以局部组件状态为主：难以快照、恢复与测试，已否决。

## Consequences

- 需要按域的 Action/Effect 样板与纪律检查。
- 无头测试、状态快照与跨端行为验证更简单。
