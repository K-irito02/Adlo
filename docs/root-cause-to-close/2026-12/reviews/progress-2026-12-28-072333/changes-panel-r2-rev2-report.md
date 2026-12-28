## 范围

- scope：changes-panel
- phase：r2
- rev：2
- 本范围文件：`adlo/frontend/src/app/regions/right-panel/FileNavigatorShell.tsx`、`adlo/frontend/src/app/regions/right-panel/hooks/useFileTreeSelectionExpansion.ts`、`adlo/frontend/src/app/regions/right-panel/hooks/useFileTreeSelectionExpansion.test.tsx`、`adlo/frontend/src/app/stores/actions/dshActions.ts`、`adlo/frontend/src/app/stores/actions/__tests__/dshActions.test.ts`。
- 跨 scope 只读上下文：`adlo/frontend/src/app/features/browser/browser-landing/localAuthPorts.ts`、`adlo/frontend/src/app/features/dsh/dshVersionRuntime.ts`。
- 需求真源：`docs/root-cause-to-close/2026-12/progress-2026-12-28-072333.md` 事项 1（多工作区文件树展开态隔离）与事项 3（DSH 同端口前缀 URL 误复用）。
- 本轮增量：`Scope changes` 标明仅 changes-panel 相对 rev1 有变化；逐文件对照 rev2 快照，仅 `dshActions.ts` 新增删除死状态的改动（rev2 diff 1948 → 3156 字节），其余 4 个 scope 文件与 rev1 逐字节相同。R2 审查轴：死代码、冗余守卫/多余防御、失效诊断日志、未使用导出/props/callback、清理链完整性，以及 R2 rev2 新增改动的注释/测试一致性。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1 [low / 死代码] 已关闭：`adlo/frontend/src/app/stores/actions/dshActions.ts` 中模块级 `lastVersionTaskSig` 声明及其注释「版本任务轮询只记状态变迁（每 400ms 轮询一次，全量记会刷屏）」已删除；`fetchVersionTask` 的 `result.ok` 分支中 `task`/`sig` 计算与空 `if (sig !== lastVersionTaskSig)` 块已删除，改为直接 `get().setDshVersionTask(result.data.task)`（仍是同一入参，无行为变化）。全仓检索 `lastVersionTaskSig` 与「状态变迁/轮询只记」零命中，无残留引用或误导注释；删除后无未使用变量/导入。rev2 未新增/改动测试文件，既有回归用例（`useFileTreeSelectionExpansion.test.tsx:66-115`、`dshActions.test.ts:568-592`、`1155-1159`）与 `tests-ack-r2-rev2.md` 条目均不受影响、仍成立。

## 新增发现

- 无。rev2 仅删除死状态与空分支，未引入新分支、导出、props、callback、注释断言或测试标题/断言漂移；上一轮「记录不修」项与清理链核对结论（`selectedFileWorkspaceId` 生产入口 `FileNavigatorShell.tsx:599`、`isDshAppUrl` 双端条件、无未消费字段/导出）保持不变。

## 记录不修

- 可选风格（既有、非本轮引入）：`dshActions.ts:402-405` 的 `if (result.ok) { get().setDshVersionTask(result.data.task); return; }` 末尾 `return` 位于函数尾部可省略；属既有写法，无行为影响，不列需修复。
- 清理链复核（R2 第 10/12/13 项）：本轮改动仅删除内部状态，无协议字段/导出/事件删除链需要跟随；`sameServiceOrigin` 与 `routeLocalUrl` 相关消费者核对同 rev1，无新增漂移。无文档事实改动（无 P5 台账项）。

## 结论

- 需修复项：0
- critical/high/medium/low：critical 0 / high 0 / medium 0 / low 0
