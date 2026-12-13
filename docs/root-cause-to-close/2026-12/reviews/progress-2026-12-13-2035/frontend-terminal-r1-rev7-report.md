## 范围

- scope：frontend-terminal
- phase：r1
- rev：7（上一轮报告：`frontend-terminal-r1-rev6-report.md`；本轮清单：`manifest-r1-rev7.md`；`Scope changes` 只把 frontend-terminal 标为有变化）
- 本轮 owner 文件里**有实际改动的只有** `adlo/frontend/src/app/features/terminal/__tests__/terminalPtyRuntimeSingleton.test.ts`：单 hunk（`@@ -77,7 +77,8 @@`），把 rev6 的注释「落地统一带解析回调（记录落地耗时）」收窄为「rAF 预算落地带解析回调（记录落地耗时）」，断言行 `expect(writeSpy).toHaveBeenCalledWith('hello', expect.any(Function))` 不变。
- 其余 5 个 owner 文件（`terminalXtermPool.ts`、`terminalPerfCounters.ts`、`__tests__/terminalXtermPool.test.ts`、`__tests__/terminalPerfCounters.test.ts`、`main.tsx`）的 rev7 diff 与 rev6 **SHA-256 逐一相同**（已用 `Get-FileHash` 对 5 对文件比对，全部 same=True），沿用 rev4/rev6 的「零 finding」结论，不重复产出。
- 只读上下文：`features/terminal/terminalXtermPool.ts`（`write` → `enqueueWrite` → `flushScheduledBatch`、`flushWriteBufferSync`、`applyGrid`）、`features/terminal/terminalPtyRuntime.ts` 侧订阅链路（经 `useTerminalPtyLifecycle` 用例进入）、`scripts/comment-claims.mjs` 的 `CLAIM_PATTERN`。
- 未运行测试、未启动 dev server、未占用端口、未跑 `git diff/log/show`；用例有效性用删除性推演判断。只读源码，只写本报告。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- **F1（rev6，low，错误注释「落地统一带解析回调」）→ 已关闭。**
  - 位置核对：`terminalPtyRuntimeSingleton.test.ts:80` 现为「rAF 预算落地带解析回调（记录落地耗时）；测试用假终端只关心写入内容。」
  - 事实核对：带解析回调的确实只有 rAF 预算落地 `flushScheduledBatch`（`terminalXtermPool.ts:330-342`，回调里 `recordOutputFlush(sessionId, batch.data.length, flushMs)`，flushMs 由 `performance.now() - start` 得出，与「记录落地耗时」逐句相符）。rev6 指认的两条无回调落地路径保持原样：`flushWriteBufferSync`（`terminalXtermPool.ts:242`）与 `flushPending`（`terminalXtermPool.ts:589`，其「恰好一个实参」还由 `__tests__/terminalXtermPool.test.ts:76` 锁定）。「统一」这个把局部事实写成全局事实的词已删除，注释不再承诺比实现多。
  - 门禁面：新注释不含 `CLAIM_PATTERN`（`scripts/comment-claims.mjs:32`）中的绝对/计数断言词，本轮也未生成 `claims-ack-r1-rev7.md`，与「无绝对断言」一致。
- **本轮无「未关闭」项需要逐条追溯**；rev6 主表只有 F1，已被这一行改动关闭。
- **本次修复未引入回归（删除性推演）**：
  1. 断言未变，仍锁住契约：把 `flushScheduledBatch` 的 `entry.terminal.write(batch.data, () => {…})`（`terminalXtermPool.ts:330`）改回单参，`expect.any(Function)` 立即变红；`toHaveBeenCalledWith` 是精确实参匹配，多传第三参同样变红，不构成空断言。
  2. 用例路径与注释口径一致：TEST 环境 `write` 在 `enqueueWrite` 之后同步调用 `flushScheduledBatch`（`terminalXtermPool.ts:511-515`），即用例驱动的是同一条带回调的落地路径；测试用假终端 `writeSpy = vi.fn()` 不执行回调、只记录实参，与「只关心写入内容」相合。
  3. 用例仍从公共入口进入（`renderHook(useTerminalPtyLifecycle)` → 单例订阅 → 池写入），未用 `as unknown as` 直接调私有方法作唯一断言。
  4. 改动只涉及一行注释字符串，不触及任何运行时分支；`terminalXtermPool.ts` / `terminalPtyRuntime.ts` 生产代码本轮零改动。

## 新增发现

- 无。

## 记录不修

- 同一行注释的第二句「测试用假终端只关心写入内容」与断言现在也校验了回调形参存在（`expect.any(Function)`）读起来略有拉扯；假终端确实从不调用回调、只记录内容，可理解为「不校验回调行为」。属 rev6 已记录的可选措辞细化，本轮未改，非回归。
- rev4/rev6 已记录并给出不修理由的项沿用不变（折叠态还过渡 `filter`、`PARSE_BUDGET_HIDDEN` 注释与回落可见预算的口径差、`HIDDEN_BACKLOG_FALLBACK` 边界差一字节、`MAX_PENDING_WRITE_BYTES` 软上限、`write` TEST 分支措辞、`registerPoolPerfProbe` 单槽注册、`maxFlushMs` 两种口径、rAF 双链、用例里 `as unknown as` 调私有方法）——本轮无新增证据。
- `tests-ack-r1-rev7.md` 未收录本用例（按「新增/改名用例」生成，本轮只改断言与注释）。属门禁流程口径，交给主代理判断，不计入代码 finding。
- 文档（ADR 0052、architecture/performance/progress）的事实与措辞按简报留给 P5，不进本表。

## 结论

- 需修复项：0
- critical/high/medium/low：0 / 0 / 0 / 0
