## 范围

- scope：dsh-startup-recovery
- phase：r1
- rev：3
- 文件：`adlo/frontend/src/app/App.tsx`、`adlo/frontend/src/app/features/browser/useWebViewLifecycle.ts`（及 `.test.ts`）、`adlo/frontend/src/app/features/dsh/dshStartupRecovery.ts`（及 `__tests__/dshStartupRecovery.test.ts`）、`adlo/frontend/src/app/stores/StoreState.ts`、`adlo/frontend/src/app/stores/actions/dshActions.ts`（及 `__tests__/dshActions.test.ts`），共 8 个前端文件；后端与 docs 仅作只读上下文。
- 说明：仅审 rev3 完整 diff（`manifest-r1-rev3.md`），未修改源码/配置，未运行测试套件、git diff/log/show 或启动 dev server/浏览器。rev3 相对 rev2 的实质变化仅在 `useWebViewLifecycle.test.ts` 新增静态 prop 竞态用例；其余 7 个文件与 rev2 审过的内容一致，本轮做 Spec + Standards 全量复核并重点核对上轮 low 项关闭情况。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1（low，lifecycle `latestUrl !== tabUrl` 守卫未被回归测试锁住）— **已关闭**：`useWebViewLifecycle.test.ts:176-244` 新增「store URL 已更新但 effect 尚未重跑时不抢先以旧裸根 URL 创建 WebView」用例。该用例用不订阅 store 的静态 `activeTab` prop（`renderHook` + 受控 `rerender`），在旧 effect 已经 `await ensureDshStartupRecovery()` 挂起后，通过 `useAppStore.setState` 把 `browserTabsById['t-dsh-race'].url` 更新为认证入口并 resolve 恢复 promise；父组件未重渲染，旧 effect 的 cleanup/`ac.abort()` 不会触发，执行流会真实走到 `useWebViewLifecycle.ts:321-326` 的 `latestUrl && latestUrl !== tabUrl` 守卫并提前返回，断言 `createWebViewForTab` 未被调用（尤其不得以旧裸根 URL 调用）。
  - 删改推演：若删除 `useWebViewLifecycle.ts:322-326` 的守卫（或去掉 `latestUrl !== tabUrl` 判断），旧 effect 在 promise resolve 后继续进入 `isLoopbackHttpUrl` 分支（`waitForLoopbackReachable` 已 mock 为立即返回 true），随即同步调用 `createWebViewForTab('t-dsh-race', 'http://127.0.0.1:3080/', ...)`，`test.ts:224` 的 `expect(createWebViewForTab).not.toHaveBeenCalled()` 会变红；`tests-ack-r1-rev3.md` 记录的主代理 `review:red-proof --revert-hunk useWebViewLifecycle.ts:2` 实测失败（exit=1）与该推演一致。
  - 恢复路径仍被锁住：`rerender({ activeTab: refreshed })` 后新 effect 以认证入口 URL 创建一次，`test.ts:227-243` 断言 `toHaveBeenCalledWith` 认证入口、`toHaveBeenCalledTimes(1)` 且不以旧裸根 URL 调用；标题「不抢先以旧裸根 URL 创建 WebView」与断言一致。
  - 其余用例继续覆盖：恢复完成前不创建 WebView / 只调一次 / 不先裸根（`114-174`），静默跳过 URL 未变走原流程（`246-283`），fresh 新标签不走门控（`285-300`）。

## 新增发现

- 无。新增用例的 mock 隔离（`beforeEach` 重置 `ensureDshStartupRecovery` 与 store 切片）、静态 prop 竞态模拟和断言均与 `useWebViewLifecycle.ts:312-327` 实现逐句相符；未引入回归或契约错误。其余 7 个文件维持 rev2 已核对的 Spec/Standards 结论：`recoverDshTabsOnStartup` 的并发复用、pending-source 先兑现、静默失败路径、SPA 子路径保留、`dshLastUrl` 剥离 query、`ensureDshStartupRecovery` 共享 promise 与异常降级、`App.tsx` 启动自检并行触发均与进度文件事项 1 需求一致，注释未发现与实现漂移。

## 记录不修

- `shouldRefreshDshTab` 按 origin（scheme+host+port）严格比较，而 `hasDshTab`/生命周期门控用 `routeLocalUrl` 把任意 loopback 的 3080 端口识别为 DSH；若遗留标签是 `localhost:3080` 会被唤起 `/dsh/open` 但不刷新。属既有 origin 语义，非本次引入，沿用上轮记录不修。
- 启动恢复对非活动遗留标签也会把含 `?token=` 的入口 URL 写入 `browserTabs` 并持久化（直到标签激活/加载后由导航结果回写根路径）；既有 `openDsh`/`browserOpenTab` 同样模式，本轮沿用，不修。
- `recoverDshTabsOnStartup` 的刷新循环与 `openDsh` 刷新段逻辑重复，可选抽共享 helper；不影响行为，本轮不做。

## 结论

- 需修复项：0
- critical/high/medium/low：各 0 / 0 / 0 / 0
