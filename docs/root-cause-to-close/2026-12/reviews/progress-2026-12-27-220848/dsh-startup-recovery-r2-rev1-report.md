## 范围

- scope：dsh-startup-recovery
- phase：r2
- rev：1
- 文件：`adlo/frontend/src/app/App.tsx`、`adlo/frontend/src/app/features/browser/useWebViewLifecycle.ts`（及 `.test.ts`）、`adlo/frontend/src/app/features/dsh/dshStartupRecovery.ts`（及 `__tests__/dshStartupRecovery.test.ts`）、`adlo/frontend/src/app/stores/StoreState.ts`、`adlo/frontend/src/app/stores/actions/dshActions.ts`（及 `__tests__/dshActions.test.ts`），共 8 个前端文件；后端与 docs 仅作只读上下文。
- 说明：仅审 R2 rev1 完整 diff（`manifest-r2-rev1.md`），未修改源码/配置/文档，未运行全量测试、git diff/log/show 或启动 dev server/浏览器。本轮为清理审查，并对 Spec + Standards 双轴做全量复核。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- 无上一轮 finding（R1 已在 rev3 收敛为零问题，结论「需修复项：0」）。

## 新增发现

- 无。
- 清理核对结果：
  - 死代码：新增导出 `ensureDshStartupRecovery` / `resetDshStartupRecoveryForTest` 与 store action `recoverDshTabsOnStartup` 均有生产或测试调用点；`StoreState.ts` 声明已由 `createDshActions` 实现并经类型检查；测试文件新增 mock/字段均被消费，无只写不读项。
  - 冗余守卫 / 多余防御：`recoverDshTabsOnStartup` 的并发重入守卫对应需求真源明示的「并发重入复用同一 promise」；`hasDshTab()` 在兑现 `applyPendingVersionSource` 后复检对应重启可能重建/移除标签（有用例锁住）；`ensureDshStartupRecovery` 的 `.catch` 对应 App 的 `void` 触发与生命周期 `await` 两处入口的降级契约；`useWebViewLifecycle.ts` 的 abort/id 守卫与 `latestUrl !== tabUrl` 守卫分别防止陈旧 effect 落地与裸根抢建，前者与既有 loopback 等待同构，后者已有 R1 rev3 新增静态 prop 竞态用例锁住。`dshVersionSourcePending` 判断也非冗余：WebView 生命周期可能早于 App 的 `applyPendingVersionSource` 调用共享入口。
  - 日志：新增日志均为 `console.debug`（跳过/失败诊断，`completed { refreshed }` 为进度文件记录的验证日志，不含 token/URL）或 `console.warn`（导航失败/未预期异常的生产告警），无应删或需降级的 `log`/`info`，无凭据泄漏。
  - 双轴复核：Spec 五项（App 并行自检触发、恢复标签 WebView 创建前门控、`/dsh/open(false)` 刷新与导航、静默失败路径、pending-source 先兑现 + 并发复用）均与进度文件事项 1 一致，无范围蔓延；Standards 未发现新违规（仅日志文本硬编码属既有日志约定，mock bridge 双端返回形状一致，注释与实现逐句相符）。

## 记录不修

- 沿用 R1 记录不修（非本次清理新增问题）：`shouldRefreshDshTab` 按 origin 严格比较与 `routeLocalUrl` 门控的 `localhost:3080` 差异、非活动遗留标签持久化 token 入口 URL、`recoverDshTabsOnStartup` 刷新循环与 `openDsh` 刷新段逻辑重复，均维持现状。

## 结论

- 需修复项：0
- critical/high/medium/low：各 0 / 0 / 0 / 0
