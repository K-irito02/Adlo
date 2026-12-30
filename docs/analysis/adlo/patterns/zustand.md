# Zustand 与持久化线索（历史）

> **历史文档**：Zustand/React Store 已随全面 Rune 迁移删除；当前状态真源为 `adlo/rune-app/src/lib.rs` 的 `State` 与各域模块。

本页只说明查阅 Store 时容易误判的模式；历史设计与规则见 [状态与桥接](../frontend.md#状态与桥接) 和 [历史持久化规则](../../../../.agents/rules/zustand-patterns.md)。

- **单一合并入口、多个归属**：从 [slicedStore](../../../../adlo/frontend/src/app/stores/slicedStore.ts) 看全部已接切片与 action；目录中的辅助类型、已被移除的切片不算状态。不要从其中注释里的固定数量推导规模或新增切片编号。
- **action 的错误/在途状态**：Store 中用独立 `isFetching` 记录异步读取，由 `finally` 或在所有出口重置；失败保留类型化错误，勿用错误提示来假定已成功。选择器从需要的字段派生对象时配 `useShallow`，数据库查询结果和纯瞬时派生不要硬塞持久化。
- **单写盘与作用域**：[persisted/registry.ts](../../../../adlo/frontend/src/app/stores/persisted/registry.ts)登记键、schema、读入与清理；`storageHelpers.ts` 是具体序列化和读写规则。按工作区保存的状态在删除、移除侧栏及读取时都用权威表剪枝，空权威表不得清空所有旧值。
- **异步变化看所有权**：切片内动作调度 IPC 和更新，跨切片需从拥有者调用，状态变化不能静默跨面板改另一个文档。编辑器保存结果与 watcher 回声由 `editorSavePipeline.ts` 的保存代际/内容指纹处理，见 [编辑器设计](../workspace.md)。

这些是既有代码读法，不意味着每个切片都实现相同异常策略，也不把 UI 缓存提升为文件/SQL 系统权威。
